//! All database reads and writes: one SQLite file, eight tables (docs/backend/2-FILES.md section 12).
//! Opening checks for damage, upgrades with a backup, and tidies up after a crash.

use crate::guard::{Mode, RULE_SECS, Rule};
use crate::prompt::Row;
use crate::proto::{
    ChatSummary, CheckResult, Effort, Evidence, FileChange, Id, LogEntry, Message, MissionTask, RanCommand, Role,
    State, StepInfo, StepState, Stored, Tokens,
};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, String>;

/// A project as saved: `file_id` is the folder's identity, `notes` the approved notes' fingerprint.
/// One file or folder in a checkpoint. `op` is the first thing done to it (created, edited,
/// deleted, folder); `before` and `after` are fingerprints, "" for no file. `copy` is the undo
/// copy's name, holding `expect`.
#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub path: String,
    pub op: String,
    pub before: String,
    pub after: String,
    pub copy: Option<String>,
    pub expect: String,
}

/// `m` is its chat's last task: your newest message, not counting steering ones the model read.
const LAST_TASK: &str =
    "m.id = (SELECT MAX(id) FROM messages WHERE chat = m.chat AND role = 'you' AND IFNULL(state, '') != 'steer')";

/// A project's last task activity, its newest check in a chat (when, and whether it failed), and
/// its latest chat: title, the model's task list (JSON), and the reply if its last task finished.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Activity {
    pub updated: u64,
    pub check: Option<(u64, bool)>,
    pub title: String,
    pub tasks: String,
    pub reply: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProjectRow {
    pub id: Id,
    pub name: String,
    pub path: String,
    pub file_id: String,
    /// Commands may read `.env` files now (GUARDRAILS section 8).
    pub env: bool,
    /// That was turned off, but you haven't confirmed that copies may remain.
    pub env_left: bool,
    pub notes: Option<String>,
    /// Secret names you added (GUARDRAILS section 8).
    pub secrets: Vec<String>,
    /// The check command you set, as you typed it (ARCHITECTURE section 9).
    pub check: Option<String>,
    /// Commands you always allow here, unused ones past 30 days left out.
    pub rules: Vec<Rule>,
}

/// Each step upgrades by one version; `PRAGMA user_version` counts the steps done.
pub const STEPS: &[&str] = &[
    r#"
CREATE TABLE projects (id INTEGER PRIMARY KEY, name TEXT NOT NULL, path TEXT NOT NULL, file_id TEXT,
  check_cmd TEXT, notes_hash TEXT, env_on INTEGER NOT NULL DEFAULT 0, rules TEXT NOT NULL DEFAULT '[]', opened INTEGER);
CREATE TABLE chats (id INTEGER PRIMARY KEY, project INTEGER REFERENCES projects(id) ON DELETE CASCADE,
  title TEXT NOT NULL, model TEXT NOT NULL, effort TEXT, mode TEXT NOT NULL DEFAULT 'manual',
  browser INTEGER NOT NULL DEFAULT 0, read_secret INTEGER NOT NULL DEFAULT 0, tasks TEXT NOT NULL DEFAULT '[]',
  draft TEXT NOT NULL DEFAULT '', updated INTEGER NOT NULL);
CREATE TABLE messages (id INTEGER PRIMARY KEY, chat INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('you', 'agent', 'thinking', 'tool', 'summary', 'divider')),
  text TEXT NOT NULL, output TEXT, tokens TEXT, state TEXT, model TEXT, evidence TEXT, created INTEGER NOT NULL);
CREATE INDEX messages_by_chat ON messages(chat, id);
CREATE TABLE actions (id INTEGER PRIMARY KEY, message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  project INTEGER REFERENCES projects(id) ON DELETE SET NULL, kind TEXT NOT NULL, target TEXT, fingerprint TEXT,
  state TEXT NOT NULL, "before" TEXT, "after" TEXT, result TEXT, output TEXT, started INTEGER, ended INTEGER);
CREATE TABLE copies (id INTEGER PRIMARY KEY, message INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  path TEXT NOT NULL, op TEXT NOT NULL, "before" TEXT, "after" TEXT, file TEXT, expires INTEGER NOT NULL);
CREATE TABLE models (key TEXT PRIMARY KEY, engine TEXT NOT NULL, file TEXT NOT NULL, size INTEGER NOT NULL,
  header TEXT, settings TEXT NOT NULL DEFAULT '{}', load_ms INTEGER, memory INTEGER, tested INTEGER);
CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE log (time INTEGER NOT NULL, kind TEXT NOT NULL, summary TEXT NOT NULL);
CREATE INDEX log_by_time ON log(time);
"#,
    r#"
ALTER TABLE projects ADD COLUMN secrets TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chats ADD COLUMN reads TEXT NOT NULL DEFAULT '{}';
"#,
    // A check row: the check command's result, from the app (3.6). SQLite can't change a
    // CHECK, so the table is made again, with foreign keys off (`run_steps`).
    r#"
CREATE TABLE messages_new (id INTEGER PRIMARY KEY, chat INTEGER NOT NULL REFERENCES chats(id) ON DELETE CASCADE,
  role TEXT NOT NULL CHECK (role IN ('you', 'agent', 'thinking', 'tool', 'summary', 'divider', 'check')),
  text TEXT NOT NULL, output TEXT, tokens TEXT, state TEXT, model TEXT, evidence TEXT, created INTEGER NOT NULL);
INSERT INTO messages_new (id, chat, role, text, output, tokens, state, model, evidence, created)
  SELECT id, chat, role, text, output, tokens, state, model, evidence, created FROM messages;
DROP TABLE messages;
ALTER TABLE messages_new RENAME TO messages;
CREATE INDEX messages_by_chat ON messages(chat, id);
"#,
    // Mission Control's last git facts per project, so the page opens at once (F19).
    r#"
ALTER TABLE projects ADD COLUMN mission TEXT;
"#,
    // When you last opened each chat, so Mission Control knows finished work you haven't seen.
    r#"
ALTER TABLE chats ADD COLUMN seen INTEGER;
"#,
    // The last Run tests in each project, from Mission Control.
    r#"
ALTER TABLE projects ADD COLUMN tests TEXT;
"#,
    // The sites you approved in each chat, and whether ordinary clicks there are allowed (F22).
    r#"
ALTER TABLE chats ADD COLUMN sites TEXT NOT NULL DEFAULT '{}';
"#,
    // Why a task failed or stopped, on your message, so it's still said after a restart.
    r#"
ALTER TABLE messages ADD COLUMN why TEXT;
"#,
];

/// Why a chat can't browse (GUARDRAILS section 8).
pub const NO_BROWSING: &str =
    "This chat can't browse: it has read a secret file, or its project's commands may read .env files";

const DB: &str = "localsmith.db";
const BACKUP: &str = "backup.db";

/// Space a file or folder takes on disk, links not followed.
fn on_disk(p: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let Ok(m) = std::fs::symlink_metadata(p) else { return 0 };
    let inside = || std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| on_disk(&e.path())).sum::<u64>();
    m.blocks() * 512 + if m.is_dir() { inside() } else { 0 }
}

/// One step of a task in an export: commands whole with how they ended, edits as a diff,
/// anything else as its line. What a step read is left out.
fn step_md(line: &str, output: &str) -> String {
    let v: serde_json::Value = serde_json::from_str(output).unwrap_or_default();
    let args: serde_json::Value = v["args"].as_str().and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let fence = |lang: &str, body: &str| {
        let longest = body.split(|c| c != '`').map(str::len).max().unwrap_or(0);
        let ticks = "`".repeat(3.max(longest + 1));
        format!("{ticks}{lang}\n{body}\n{ticks}\n")
    };
    let lines = |sign: char, s: &str| s.lines().map(|l| format!("{sign}{l}")).collect::<Vec<_>>().join("\n");
    let s = |k: &str| args[k].as_str().unwrap_or("");
    match v["name"].as_str() {
        Some("run_command") => {
            let ended = v["result"].as_str().and_then(|r| r.lines().next()).unwrap_or("");
            format!("\n{}{ended}\n", fence("sh", s("command")))
        }
        Some("edit_file") => format!(
            "\n`{}`\n{}",
            s("path"),
            fence("diff", &format!("{}\n{}", lines('-', s("old")), lines('+', s("new"))))
        ),
        Some("create_file") => format!("\n`{}`, new\n{}", s("path"), fence("diff", &lines('+', s("text")))),
        _ => format!("\n*{line}*\n"),
    }
}
const DAY: u64 = 86_400;
const PAGE: usize = 50;

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub struct Db {
    conn: Connection,
    dir: PathBuf,
}

/// What opening found, for the app to be told.
#[derive(Debug, Default, PartialEq)]
pub struct Opened {
    /// A damaged database was kept here, and a new one started.
    pub damaged: Option<PathBuf>,
    pub upgraded_from: Option<u32>,
    /// Tasks marked interrupted because the core stopped while they ran.
    pub interrupted: usize,
}

/// A change a task made: its kind, target and result, and the files a command changed.
type Act = (String, String, String, Vec<String>);

impl Db {
    pub fn open(dir: &Path) -> Result<(Db, Opened)> {
        Db::open_with(dir, STEPS)
    }

    pub fn open_with(dir: &Path, steps: &[&str]) -> Result<(Db, Opened)> {
        let mut opened = Opened::default();
        let conn = match connect(&dir.join(DB)) {
            Ok(c) => c,
            Err(e) if damaged(&e) => {
                opened.damaged = Some(set_aside(dir)?);
                connect(&dir.join(DB)).map_err(err)?
            }
            Err(e) => return Err(format!("can't open the database: {e}")),
        };
        let mut db = Db { conn, dir: dir.to_path_buf() };
        opened.upgraded_from = db.upgrade(steps)?;
        let t = now();
        db.conn.execute("DELETE FROM log WHERE time < ?1", [t.saturating_sub(30 * DAY)]).map_err(err)?;
        let backup = dir.join(BACKUP);
        if std::fs::metadata(&backup)
            .and_then(|m| m.modified())
            .is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() > 7 * DAY))
        {
            std::fs::remove_file(&backup).map_err(err)?;
        }
        opened.interrupted = db.recover()?;
        if let Some(p) = &opened.damaged {
            db.log("damage", &format!("database damaged; kept as {}", file_name(p)))?;
        }
        Ok((db, opened))
    }

    /// Copy, upgrade in one step, check; if anything fails, put the copy back.
    fn upgrade(&mut self, steps: &[&str]) -> Result<Option<u32>> {
        let have: u32 = self.conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(err)?;
        let want = steps.len() as u32;
        if have > want {
            return Err(format!("the database is version {have}, newer than this core ({want})"));
        }
        if have == want {
            return Ok(None);
        }
        let backup = self.dir.join(BACKUP);
        if have > 0 {
            let _ = std::fs::remove_file(&backup);
            self.conn.execute("VACUUM INTO ?1", [backup.to_string_lossy()]).map_err(err)?;
        }
        let tried = self.run_steps(&steps[have as usize..], want).and_then(|_| self.check());
        if let Err(e) = tried {
            if have > 0 {
                self.restore(&backup)?;
            }
            return Err(format!("upgrade from version {have} failed, nothing changed: {e}"));
        }
        if have > 0 {
            self.log("upgrade", &format!("database upgraded from version {have} to {want}"))?;
        }
        Ok((have > 0).then_some(have))
    }

    /// Foreign keys are off while the steps run, so a table made again keeps the rows that
    /// point at it; `check` then looks for any broken link.
    fn run_steps(&mut self, steps: &[&str], want: u32) -> Result<()> {
        self.conn.execute_batch("PRAGMA foreign_keys = OFF").map_err(err)?;
        let done = (|| {
            let tx = self.conn.transaction().map_err(err)?;
            for step in steps {
                tx.execute_batch(step).map_err(err)?;
            }
            tx.pragma_update(None, "user_version", want).map_err(err)?;
            tx.commit().map_err(err)
        })();
        self.conn.execute_batch("PRAGMA foreign_keys = ON").map_err(err)?;
        done
    }

    fn check(&self) -> Result<()> {
        let ok: String = self.conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(err)?;
        let broken: Option<String> =
            self.conn.query_row("PRAGMA foreign_key_check", [], |r| r.get(0)).optional().map_err(err)?;
        match (ok.as_str(), broken) {
            ("ok", None) => Ok(()),
            (_, Some(table)) => Err(format!("a row in {table} points at nothing")),
            (problem, _) => Err(problem.to_string()),
        }
    }

    fn restore(&mut self, backup: &Path) -> Result<()> {
        let fresh = Connection::open_in_memory().map_err(err)?;
        drop(std::mem::replace(&mut self.conn, fresh));
        for end in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(self.dir.join(format!("{DB}{end}")));
        }
        std::fs::copy(backup, self.dir.join(DB)).map_err(err)?;
        self.conn = connect(&self.dir.join(DB)).map_err(err)?;
        Ok(())
    }

    /// After a crash: nothing starts again by itself, and waiting approvals are cancelled.
    /// Changes saved as "starting" are left for `task::after_crash`, which can look at the files.
    fn recover(&self) -> Result<usize> {
        let live = "role = 'you' AND state IN ('queued', 'loading', 'working', 'waiting')";
        let count = format!("SELECT COUNT(*) FROM messages WHERE {live}");
        let n = self.conn.query_row(&count, [], |r| r.get::<_, i64>(0)).map_err(err)? as usize;
        if n > 0 {
            let sql = "UPDATE messages SET state = 'interrupted', why = 'Localsmith closed before it ended' WHERE";
            self.conn.execute(&format!("{sql} {live}"), []).map_err(err)?;
        }
        self.conn.execute("UPDATE actions SET state = 'denied' WHERE state = 'waiting'", []).map_err(err)?;
        if n > 0 {
            self.log("crash", &format!("{n} unfinished tasks marked interrupted"))?;
        }
        Ok(n)
    }

    // ---- Activity log: never secrets, file contents or chat text ----

    pub fn log(&self, kind: &str, summary: &str) -> Result<()> {
        self.conn.execute("INSERT INTO log VALUES (?1, ?2, ?3)", params![now(), kind, summary]).map(|_| ()).map_err(err)
    }

    /// Newest first, 100 at a time.
    /// A page never ends partway through a second, as the next page starts before the last one's
    /// time: it may hold more than 100 lines when many share that second.
    pub fn log_page(&self, before: Option<u64>) -> Result<(Vec<LogEntry>, bool)> {
        let sql = "SELECT time, summary FROM log WHERE time < ?1 AND time >= IFNULL(
                     (SELECT time FROM log WHERE time < ?1 ORDER BY time DESC, rowid DESC LIMIT 1 OFFSET 99), 0)
                   ORDER BY time DESC, rowid DESC";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let rows =
            q.query_map([before.unwrap_or(u64::MAX >> 1)], |r| Ok(LogEntry { time: r.get(0)?, text: r.get(1)? }));
        let entries: Vec<LogEntry> = rows.map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
        let oldest = entries.last().map_or(0, |e| e.time);
        let sql = "SELECT EXISTS (SELECT 1 FROM log WHERE time < ?1)";
        let more = !entries.is_empty() && self.conn.query_row(sql, [oldest], |r| r.get(0)).map_err(err)?;
        Ok((entries, more))
    }

    // ---- Chats ----

    pub fn chats(&self) -> Result<Vec<ChatSummary>> {
        let mut q = self
            .conn
            .prepare(
                "SELECT c.id, c.title, c.model, c.effort, c.updated, c.project, c.mode,
                   (SELECT state FROM messages m WHERE m.chat = c.id AND m.role = 'you' AND m.state <> 'steer'
                    ORDER BY m.id DESC LIMIT 1), c.browser
                 FROM chats c
                 ORDER BY (SELECT MAX(id) FROM messages m WHERE m.chat = c.id) DESC, c.id DESC",
            )
            .map_err(err)?;
        let rows = q.query_map([], |r| {
            let effort: Option<String> = r.get(3)?;
            let state: Option<String> = r.get(7)?;
            Ok(ChatSummary {
                chat: r.get(0)?,
                title: r.get(1)?,
                model: r.get(2)?,
                effort: effort.and_then(|e| word(&e)),
                state: state.as_deref().and_then(word).unwrap_or(State::Done),
                updated: r.get(4)?,
                project: r.get(5)?,
                mode: word(&r.get::<_, String>(6)?).unwrap_or(crate::proto::ChatMode::Manual),
                browser: r.get(8)?,
            })
        });
        rows.map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// A new chat with its first message, queued. Model and effort default to the settings.
    #[cfg(test)]
    pub fn create_chat(&self, text: &str, model: Option<&str>, effort: Option<Effort>) -> Result<(Id, Id)> {
        self.create_chat_in(None, text, (model, effort, None))
    }

    /// The same, in a project (`+` on a project), and in the mode you chose (Manual if none),
    /// saved before the message is queued. The caller refuses a missing project; the database
    /// refuses an unknown one.
    #[cfg(test)]
    pub fn create_chat_in(
        &self,
        project: Option<Id>,
        text: &str,
        how: (Option<&str>, Option<Effort>, Option<Mode>),
    ) -> Result<(Id, Id)> {
        self.create_chat_with(project, (text, None), how)
    }

    /// A new chat, its first message saved with what you attached (`attached`, as JSON).
    pub fn create_chat_with(
        &self,
        project: Option<Id>,
        (text, attached): (&str, Option<&str>),
        how: (Option<&str>, Option<Effort>, Option<Mode>),
    ) -> Result<(Id, Id)> {
        let (model, effort, mode) = how;
        let mode = MODES.iter().find(|(_, m)| Some(*m) == mode).map_or("manual", |(w, _)| w);
        let model = match model {
            Some(m) => m.to_string(),
            None => self.default_model()?,
        };
        let effort = match effort {
            Some(e) => Some(e),
            None => word(&self.setting("default_effort")?),
        };
        let title = first_title(text);
        self.conn
            .execute(
                "INSERT INTO chats (title, model, effort, updated, project, mode) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![title, model, effort.map(name), now(), project, mode],
            )
            .map_err(err)?;
        let chat = self.conn.last_insert_rowid() as Id;
        let message = self.send_with(chat, text, attached)?;
        self.log("chat", &format!("chat {chat} created with {model}"))?;
        Ok((chat, message))
    }

    /// Saves your message, marked queued: the message is the task.
    #[cfg(test)]
    pub fn send(&self, chat: Id, text: &str) -> Result<Id> {
        self.send_with(chat, text, None)
    }

    /// Your message with what you attached, as JSON, kept in its `output` until its task reads them.
    pub fn send_with(&self, chat: Id, text: &str, attached: Option<&str>) -> Result<Id> {
        self.exists(chat)?;
        let t = now();
        let sql =
            "INSERT INTO messages (chat, role, text, output, state, created) VALUES (?1, 'you', ?2, ?3, 'queued', ?4)";
        self.conn.execute(sql, params![chat, text, attached, t]).map_err(err)?;
        let id = self.conn.last_insert_rowid() as Id;
        self.conn.execute("UPDATE chats SET updated = ?1 WHERE id = ?2", params![t, chat]).map_err(err)?;
        Ok(id)
    }

    /// A steering message (F12), saved as yours so the model and the app see it: `read` after a
    /// step (state `steer`, never a task), or not read because the task ended first (`stopped`).
    pub fn save_steer(&self, chat: Id, text: &str, read: bool) -> Result<Id> {
        let (t, state) = (now(), if read { "steer" } else { "stopped" });
        let sql = "INSERT INTO messages (chat, role, text, state, created) VALUES (?1, 'you', ?2, ?3, ?4)";
        self.conn.execute(sql, params![chat, text, state, t]).map_err(err)?;
        let id = self.conn.last_insert_rowid() as Id;
        self.conn.execute("UPDATE chats SET updated = ?1 WHERE id = ?2", params![t, chat]).map_err(err)?;
        Ok(id)
    }

    /// Whether one of the chat's tasks hasn't finished: only then can you steer it.
    pub fn chat_busy(&self, chat: Id) -> Result<bool> {
        self.exists(chat)?;
        let sql = "SELECT COUNT(*) FROM messages WHERE chat = ?1 AND role = 'you'
                   AND state IN ('queued', 'loading', 'working', 'waiting')";
        Ok(self.conn.query_row(sql, [chat], |r| r.get::<_, u32>(0)).map_err(err)? != 0)
    }

    /// Up to 50 of your messages and replies, newest first, older than `before` if given. Undo's
    /// dividers come too; a model switch's don't, since the app draws those with the model's name.
    pub fn messages(&self, chat: Id, before: Option<Id>) -> Result<(Vec<Message>, bool)> {
        self.exists(chat)?;
        let mut q = self
            .conn
            .prepare(
                "SELECT id, role, text, state, model, created,
                   (SELECT t.text FROM messages t WHERE t.chat = m.chat AND t.role = 'thinking' AND t.id < m.id
                      AND t.id > (SELECT IFNULL(MAX(p.id), 0) FROM messages p
                                  WHERE p.chat = m.chat AND p.role <> 'thinking' AND p.id < m.id)
                    ORDER BY t.id DESC LIMIT 1), evidence, json_extract(output, '$.name'), json_extract(output, '$.result'), why
                 FROM messages m WHERE chat = ?1 AND id < ?2 AND (role IN ('you', 'agent', 'tool', 'check', 'summary') OR (role = 'divider' AND model IS NULL))
                 ORDER BY id DESC LIMIT ?3",
            )
            .map_err(err)?;
        let rows = q.query_map(params![chat, before.unwrap_or(i64::MAX as u64), PAGE + 1], |r| {
            let role: String = r.get(1)?;
            let state: Option<String> = r.get(3)?;
            Ok(Message {
                message: r.get(0)?,
                role: match role.as_str() {
                    "you" if state.as_deref() == Some("steer") => Role::Steer,
                    "you" => Role::User,
                    "tool" => Role::Tool,
                    "divider" => Role::Divider,
                    "check" => Role::Check,
                    "summary" => Role::Summary,
                    _ => Role::Assistant,
                },
                text: r.get(2)?,
                thinking: r.get(6)?,
                state: state.as_deref().and_then(word).unwrap_or(State::Done),
                model: r.get(4)?,
                time: r.get(5)?,
                evidence: r.get::<_, Option<String>>(7)?.and_then(|e| serde_json::from_str(&e).ok()),
                step: (role == "tool")
                    .then(|| step_info(r.get(8).ok().flatten(), state.as_deref(), r.get(9).ok().flatten())),
                why: r.get(10)?,
            })
        });
        let mut out: Vec<Message> = rows.map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
        let more = out.len() > PAGE;
        out.truncate(PAGE);
        Ok((out, more))
    }

    /// Your first message, while the chat still has the long name taken from it (over 5 words,
    /// or cut): the model may then name it (UI.md section 2). A name you gave is kept.
    pub fn to_name(&self, chat: Id) -> Result<Option<String>> {
        let sql = "SELECT c.title, m.text FROM chats c JOIN messages m ON m.chat = c.id AND m.role = 'you'
                   WHERE c.id = ?1 ORDER BY m.id LIMIT 1";
        let row: Option<(String, String)> =
            self.conn.query_row(sql, [chat], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(err)?;
        let long = |t: &str, text: &str| t.split_whitespace().count() > 5 || first_line(text).chars().count() > 60;
        Ok(row.filter(|(t, text)| *t == first_title(text) && long(t, text)).map(|(_, text)| text))
    }

    pub fn set_chat(&self, chat: Id, title: Option<&str>, model: Option<&str>, effort: Option<Effort>) -> Result<()> {
        self.exists(chat)?;
        if title.is_some_and(|t| t.trim().is_empty() || t.chars().count() > 200) {
            return Err("a title needs 1 to 200 characters".into());
        }
        self.conn
            .execute(
                "UPDATE chats SET title = IFNULL(?1, title), model = IFNULL(?2, model), effort = IFNULL(?3, effort) WHERE id = ?4",
                params![title.map(str::trim), model, effort.map(name), chat],
            )
            .map(|_| ())
            .map_err(err)
    }

    /// Its rows, its outputs and undo folders, and the upgrade backup, which holds a copy of it.
    pub fn delete_chat(&self, chat: Id) -> Result<()> {
        self.exists(chat)?;
        self.conn.execute("DELETE FROM chats WHERE id = ?1", [chat]).map_err(err)?;
        for folder in ["outputs", "undo"] {
            match std::fs::remove_dir_all(self.dir.join(folder).join(chat.to_string())) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(err(e)),
                _ => {}
            }
        }
        match std::fs::remove_file(self.dir.join(BACKUP)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(err(e)),
            _ => {}
        }
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).map_err(err)?;
        self.log("chat", &format!("chat {chat} deleted"))
    }

    /// Marks a task stopped if it hasn't finished, and its waiting approval denied. Returns how many were.
    pub fn stop(&self, message: Option<Id>) -> Result<usize> {
        let sql = "UPDATE actions SET state = 'denied' WHERE state = 'waiting' AND (?1 IS NULL OR message = ?1)";
        self.conn.execute(sql, [message]).map_err(err)?;
        let sql = "UPDATE messages SET state = 'stopped'
                   WHERE role = 'you' AND state IN ('queued', 'loading', 'working', 'waiting') AND (?1 IS NULL OR id = ?1)";
        self.conn.execute(sql, [message]).map_err(err)
    }

    // ---- Tasks: the message is the task (Backend 1 section 4) ----

    /// Queued tasks, oldest first, or one task waiting for you; each with its chat's project.
    pub fn tasks(&self, waiting: Option<Id>) -> Result<Vec<(Task, Option<Id>)>> {
        let sql = "SELECT m.chat, m.id, c.model, c.effort, c.project FROM messages m JOIN chats c ON c.id = m.chat
                   WHERE m.role = 'you' AND (m.state = 'queued' AND ?1 IS NULL OR m.state = 'waiting' AND m.id = ?1)
                   ORDER BY m.id";
        let row = |r: &rusqlite::Row| {
            let effort = r.get::<_, Option<String>>(3)?.and_then(|e| word(&e));
            Ok(((r.get(0)?, r.get(1)?, r.get(2)?, effort), r.get(4)?))
        };
        self.conn
            .prepare(sql)
            .map_err(err)?
            .query_map([waiting], row)
            .map_err(err)?
            .collect::<rusqlite::Result<_>>()
            .map_err(err)
    }

    /// What you attached to a message, as JSON: given once, as its task starts, then cleared.
    pub fn take_attached(&self, message: Id) -> Result<Option<String>> {
        let sql = "SELECT output FROM messages WHERE id = ?1 AND role = 'you'";
        let got: Option<Option<String>> = self.conn.query_row(sql, [message], |r| r.get(0)).optional().map_err(err)?;
        self.conn
            .execute("UPDATE messages SET output = NULL WHERE id = ?1 AND role = 'you'", [message])
            .map_err(err)?;
        Ok(got.flatten())
    }

    /// A task's calls saved but not yet answered, set aside while it waited: row, line, record.
    pub fn pending_calls(&self, chat: Id, task: Id) -> Result<Vec<(Id, String, String)>> {
        let sql = "SELECT id, text, output FROM messages WHERE chat = ?1 AND id > ?2 AND role = 'tool'
                   AND json_extract(output, '$.result') = '' ORDER BY id";
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?));
        self.conn
            .prepare(sql)
            .map_err(err)?
            .query_map([chat, task], row)
            .map_err(err)?
            .collect::<rusqlite::Result<_>>()
            .map_err(err)
    }

    /// Moves a task on and saves its counts. A task you stopped stays stopped: its state now is returned.
    pub fn set_state(&self, message: Id, state: State, tokens: Option<&Tokens>) -> Result<State> {
        let tokens = tokens.map(|t| serde_json::to_string(t).unwrap_or_default());
        let sql = "UPDATE messages SET state = CASE state WHEN 'stopped' THEN state ELSE ?2 END,
                   tokens = IFNULL(?3, tokens) WHERE id = ?1 AND role = 'you' RETURNING state";
        let now: String = self.conn.query_row(sql, params![message, name(state), tokens], |r| r.get(0)).map_err(err)?;
        word(&now).ok_or_else(|| format!("a task in state {now:?}"))
    }

    /// Keeps why a task ended, or that nothing went wrong.
    pub fn set_why(&self, message: Id, why: Option<&str>) -> Result<()> {
        let why = why.filter(|w| !w.is_empty()).map(crate::secrets::hide_keys);
        let sql = "UPDATE messages SET why = ?2 WHERE id = ?1 AND role = 'you'";
        self.conn.execute(sql, params![message, why]).map(|_| ()).map_err(err)
    }

    /// A chat's messages in order, up to and including `upto`, for the prompt.
    pub fn rows(&self, chat: Id, upto: Id) -> Result<Vec<Row>> {
        let sql = "SELECT role, text, output FROM messages WHERE chat = ?1 AND id <= ?2 ORDER BY id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let rows =
            q.query_map(params![chat, upto], |r| Ok(Row { role: r.get(0)?, text: r.get(1)?, output: r.get(2)? }));
        rows.map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// The model that last replied in a chat before `message`, or that a divider switched to.
    pub fn last_model(&self, chat: Id, message: Id) -> Result<Option<String>> {
        let sql = "SELECT model FROM messages WHERE chat = ?1 AND id < ?2 AND role IN ('agent', 'divider')
                   AND model IS NOT NULL ORDER BY id DESC LIMIT 1";
        self.conn.query_row(sql, params![chat, message], |r| r.get(0)).optional().map_err(err)
    }

    /// Saves a reply's text or thinking as it grows: a new row the first time, then the same row.
    pub fn save_part(&self, chat: Id, row: Option<Id>, role: &str, text: &str, model: &str) -> Result<Id> {
        if let Some(id) = row {
            self.conn.execute("UPDATE messages SET text = ?2 WHERE id = ?1", params![id, text]).map_err(err)?;
            return Ok(id);
        }
        let sql = "INSERT INTO messages (chat, role, text, model, created) VALUES (?1, ?2, ?3, ?4, ?5)";
        self.conn.execute(sql, params![chat, role, text, model, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// Saves a summary of older messages (ARCHITECTURE section 6): `keep` rows just before it
    /// still go to the model whole, after the summary.
    pub fn save_summary(&self, chat: Id, text: &str, model: &str, keep: usize) -> Result<Id> {
        let sql =
            "INSERT INTO messages (chat, role, text, output, model, created) VALUES (?1, 'summary', ?2, ?3, ?4, ?5)";
        let output = serde_json::json!({ "keep": keep }).to_string();
        self.conn.execute(sql, params![chat, text, output, model, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// How a tool row's step ended, for its mark in the chat.
    /// `why`: a few words for you when it didn't work, kept so they still show when the chat is
    /// opened again.
    pub fn step_ended(&self, row: Id, state: StepState, why: Option<&str>) -> Result<()> {
        let sql = "UPDATE messages SET state = ?2, why = ?3 WHERE id = ?1 AND role = 'tool'";
        self.conn.execute(sql, params![row, name(state), why]).map(|_| ()).map_err(err)
    }

    /// Saves a tool row: the line you see, and its call and result for the model.
    pub fn save_tool(&self, chat: Id, row: Option<Id>, text: &str, output: &str) -> Result<Id> {
        if let Some(id) = row {
            let sql = "UPDATE messages SET text = ?2, output = ?3 WHERE id = ?1";
            self.conn.execute(sql, params![id, text, output]).map_err(err)?;
            return Ok(id);
        }
        let sql = "INSERT INTO messages (chat, role, text, output, created) VALUES (?1, 'tool', ?2, ?3, ?4)";
        self.conn.execute(sql, params![chat, text, output, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// The result of a task's last check, from its check row. A chat runs one task at a time.
    pub fn last_check(&self, chat: Id, task: Id) -> Result<Option<CheckResult>> {
        let sql = "SELECT output FROM messages WHERE chat = ?1 AND id > ?2 AND role = 'check' ORDER BY id DESC LIMIT 1";
        let out: Option<Option<String>> =
            self.conn.query_row(sql, params![chat, task], |r| r.get(0)).optional().map_err(err)?;
        let v: Option<serde_json::Value> = out.flatten().and_then(|o| serde_json::from_str(&o).ok());
        Ok(v.and_then(|v| serde_json::from_value(v["result"].clone()).ok()))
    }

    /// Saves a check row: the line you see, its result, and whether it passed (its state).
    pub fn save_check(&self, chat: Id, row: Option<Id>, text: &str, output: &str, ok: bool) -> Result<Id> {
        let state = if ok { "done" } else { "failed" };
        if let Some(id) = row {
            let sql = "UPDATE messages SET text = ?2, output = ?3, state = ?4 WHERE id = ?1 AND role = 'check'";
            self.conn.execute(sql, params![id, text, output, state]).map_err(err)?;
            return Ok(id);
        }
        let sql =
            "INSERT INTO messages (chat, role, text, output, state, created) VALUES (?1, 'check', ?2, ?3, ?4, ?5)";
        self.conn.execute(sql, params![chat, text, output, state, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// The chat's project: its id, folder, saved identity, and the `.env` switch.
    pub fn chat_project(&self, chat: Id) -> Result<Option<(Id, String, String, bool)>> {
        let sql =
            "SELECT p.id, p.path, IFNULL(p.file_id, ''), p.env_on = 1 FROM chats c JOIN projects p ON p.id = c.project
                   WHERE c.id = ?1";
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
        self.conn.query_row(sql, [chat], row).optional().map_err(err)
    }

    // ---- Projects (F7) ----

    /// Every project, oldest first.
    pub fn projects(&self) -> Result<Vec<ProjectRow>> {
        let sql =
            "SELECT id, name, path, IFNULL(file_id, ''), env_on = 1, notes_hash, secrets, check_cmd, env_on = 2, rules
                   FROM projects ORDER BY id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let row = |r: &rusqlite::Row| {
            Ok(ProjectRow {
                id: r.get(0)?,
                name: r.get(1)?,
                path: r.get(2)?,
                file_id: r.get(3)?,
                env: r.get(4)?,
                notes: r.get(5)?,
                secrets: serde_json::from_str(&r.get::<_, String>(6)?).unwrap_or_default(),
                check: r.get(7)?,
                env_left: r.get(8)?,
                rules: kept(serde_json::from_str(&r.get::<_, String>(9)?).unwrap_or_default()),
            })
        };
        q.query_map([], row).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn project(&self, id: Id) -> Result<Option<ProjectRow>> {
        Ok(self.projects()?.into_iter().find(|p| p.id == id))
    }

    pub fn add_project(&self, name: &str, path: &str, file_id: &str, notes: Option<&str>) -> Result<Id> {
        let sql = "INSERT INTO projects (name, path, file_id, notes_hash, opened) VALUES (?1, ?2, ?3, ?4, ?5)";
        self.conn.execute(sql, params![name, path, file_id, notes, now()]).map_err(err)?;
        let id = self.conn.last_insert_rowid() as Id;
        self.log("project", &format!("project {id} added: {path}"))?;
        Ok(id)
    }

    /// You chose the folder again for a missing project.
    pub fn repoint_project(&self, id: Id, path: &str, file_id: &str) -> Result<()> {
        let sql = "UPDATE projects SET path = ?2, file_id = ?3 WHERE id = ?1";
        if self.conn.execute(sql, params![id, path, file_id]).map_err(err)? == 0 {
            return Err(format!("no project {id}"));
        }
        self.log("project", &format!("project {id} chosen again: {path}"))
    }

    /// A new name, and notes approved (`Some(Some(hash))`) or turned off (`Some(None)`).
    pub fn set_project(&self, id: Id, name: Option<&str>, notes: Option<Option<&str>>) -> Result<()> {
        self.conn
            .execute("UPDATE projects SET name = IFNULL(?2, name) WHERE id = ?1", params![id, name])
            .map_err(err)?;
        if let Some(n) = notes {
            self.conn.execute("UPDATE projects SET notes_hash = ?2 WHERE id = ?1", params![id, n]).map_err(err)?;
            self.log("project", &format!("project {id}: notes {}", if n.is_some() { "approved" } else { "off" }))?;
        }
        Ok(())
    }

    /// Saves the secret names you added. Commands' rules change with them, so saved "always
    /// allow" rules no longer match and ask again.
    pub fn set_secrets(&self, id: Id, names: &[String]) -> Result<()> {
        let text = serde_json::to_string(names).map_err(err)?;
        self.conn.execute("UPDATE projects SET secrets = ?2 WHERE id = ?1", params![id, text]).map_err(err)?;
        self.log("project", &format!("project {id}: {} secret names added", names.len()))
    }

    /// Saves the check command you typed, or none.
    pub fn set_check(&self, id: Id, command: Option<&str>) -> Result<()> {
        self.conn.execute("UPDATE projects SET check_cmd = ?2 WHERE id = ?1", params![id, command]).map_err(err)?;
        self.log("project", &format!("project {id}: check command {}", if command.is_some() { "set" } else { "off" }))
    }

    /// Deletes the project's row and its saved rules; its chats move to Recents. Refused while
    /// one of its tasks is unfinished. Returns how many chats moved.
    pub fn remove_project(&self, id: Id) -> Result<u32> {
        let tx = self.conn.unchecked_transaction().map_err(err)?;
        if self.project_busy(id)? {
            return Err("A task in this project hasn't finished; stop it first".into());
        }
        let moved = tx.execute("UPDATE chats SET project = NULL WHERE project = ?1", [id]).map_err(err)? as u32;
        if tx.execute("DELETE FROM projects WHERE id = ?1", [id]).map_err(err)? == 0 {
            return Err(format!("no project {id}"));
        }
        tx.commit().map_err(err)?;
        Ok(moved)
    }

    /// Whether a task in the project hasn't finished.
    pub fn project_busy(&self, id: Id) -> Result<bool> {
        let busy = "SELECT COUNT(*) FROM messages m JOIN chats c ON c.id = m.chat WHERE c.project = ?1
                    AND m.role = 'you' AND m.state IN ('queued', 'loading', 'working', 'waiting')";
        Ok(self.conn.query_row(busy, [id], |r| r.get::<_, u32>(0)).map_err(err)? > 0)
    }

    /// Links a Recents chat to a project. Not while one of its tasks is unfinished.
    pub fn move_chat(&self, chat: Id, project: Id) -> Result<()> {
        self.project(project)?.ok_or_else(|| format!("no project {project}"))?;
        // Browsing stops if the project's commands may read .env files (GUARDRAILS section 8).
        let sql = "UPDATE chats SET project = ?2,
                   browser = browser AND NOT EXISTS (SELECT 1 FROM projects p WHERE p.id = ?2 AND p.env_on != 0)
                   WHERE id = ?1 AND project IS NULL AND NOT EXISTS
                   (SELECT 1 FROM messages m WHERE m.chat = ?1 AND m.role = 'you' AND m.state IN ('queued', 'loading', 'working', 'waiting'))";
        if self.conn.execute(sql, params![chat, project]).map_err(err)? == 0 {
            return Err("Only a Recents chat with no task running can move into a project".into());
        }
        Ok(())
    }

    /// Files the chat's tasks edited or created, for the Files panel's `M` and `A`: each path
    /// once, "created" if a task made it.
    pub fn changed_files(&self, chat: Id) -> Result<Vec<(String, String)>> {
        let sql = "SELECT a.target, MAX(a.kind = 'create') FROM actions a JOIN messages m ON m.id = a.message
                   WHERE m.chat = ?1 AND a.kind IN ('edit', 'create') AND a.state = 'done' AND a.target IS NOT NULL
                   GROUP BY a.target";
        let row = |r: &rusqlite::Row| {
            Ok((r.get::<_, String>(0)?, if r.get::<_, bool>(1)? { "created" } else { "edited" }.to_string()))
        };
        self.conn
            .prepare(sql)
            .map_err(err)?
            .query_map([chat], row)
            .map_err(err)?
            .collect::<rusqlite::Result<_>>()
            .map_err(err)
    }

    /// The model's task list for the chat, as saved: a JSON list (UI.md section 12).
    pub fn chat_tasks(&self, chat: Id) -> Result<String> {
        self.conn.query_row("SELECT tasks FROM chats WHERE id = ?1", [chat], |r| r.get(0)).map_err(err)
    }

    /// The model's task list for the chat (UI.md section 12).
    pub fn set_tasks(&self, chat: Id, tasks: &str) -> Result<()> {
        self.conn.execute("UPDATE chats SET tasks = ?2 WHERE id = ?1", params![chat, tasks]).map(|_| ()).map_err(err)
    }

    /// The data folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// A second connection to the same database, for the worker thread. Opening's checks were done.
    pub fn another(&self) -> Result<Db> {
        Ok(Db { conn: connect(&self.dir.join(DB)).map_err(err)?, dir: self.dir.clone() })
    }

    /// The chat as Markdown: title, then each message under who wrote it.
    pub fn export(&self, chat: Id) -> Result<String> {
        let title: String =
            self.conn.query_row("SELECT title FROM chats WHERE id = ?1", [chat], |r| r.get(0)).map_err(err)?;
        let sql = "SELECT role, text, model, IFNULL(output, '') FROM messages
                   WHERE chat = ?1 AND role IN ('you', 'agent', 'tool', 'check') ORDER BY id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let mut md = format!("# {title}\n");
        let rows = q.query_map([chat], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Option<String>>(2)?, r.get(3)?))
        });
        for row in rows.map_err(err)? {
            let (role, text, model, output): (String, String, Option<String>, String) = row.map_err(err)?;
            md.push_str(&match role.as_str() {
                "you" => format!("\n**You**\n\n{text}\n"),
                "agent" => format!("\n**{}**\n\n{text}\n", model.unwrap_or_else(|| "Model".into())),
                "tool" => step_md(&text, &output),
                _ => format!("\n*{text}*\n"),
            });
        }
        Ok(md)
    }

    /// The data folder by part, as Settings shows it: space on disk, links not followed.
    pub fn storage(&self) -> Vec<Stored> {
        let parts: [(&str, &[&str]); 7] = [
            ("Chats, settings and log", &["localsmith.db", "localsmith.db-wal", "localsmith.db-shm"]),
            ("Upgrade backup", &[BACKUP]),
            ("Undo copies", &["undo"]),
            ("Command output", &["outputs"]),
            ("Projects' private home folders", &["homes"]),
            ("Commands' scratch space", &["work", "packages"]),
            ("The model engine's copy", &["engine"]),
        ];
        let size = |names: &[&str]| names.iter().map(|n| on_disk(&self.dir.join(n))).sum();
        parts.iter().map(|(part, names)| Stored { part: (*part).into(), bytes: size(names) }).collect()
    }

    /// Empties the activity log, keeping one line that says so.
    pub fn clear_log(&self) -> Result<()> {
        self.conn.execute("DELETE FROM log", []).map_err(err)?;
        self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).map_err(err)?;
        self.log("log", "activity log cleared")
    }

    fn exists(&self, chat: Id) -> Result<()> {
        let found =
            self.conn.query_row("SELECT 1 FROM chats WHERE id = ?1", [chat], |_| Ok(())).optional().map_err(err)?;
        found.ok_or_else(|| format!("no chat {chat}"))
    }

    // ---- Models ----

    /// The header facts saved for this file, if its size and time haven't changed.
    pub fn header(&self, file: &Path, size: u64, modified: u64) -> Result<Option<String>> {
        let sql = "SELECT header FROM models WHERE file = ?1 AND size = ?2 AND json_extract(header, '$.modified') = ?3";
        let q = self.conn.query_row(sql, params![file.to_string_lossy(), size, modified], |r| r.get(0));
        q.optional().map_err(err)
    }

    /// Saves a model as found. Its settings record is made the first time and then kept, except
    /// that when the model is newly trusted or no longer trusted (tools differ), it takes the
    /// new record's context and tools. What was measured is kept.
    pub fn found(&self, key: &str, engine: &str, file: &str, size: u64, header: &str, record: &str) -> Result<()> {
        let sql = "INSERT INTO models (key, engine, file, size, header, settings) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            ON CONFLICT(key) DO UPDATE SET engine = ?2, file = ?3, size = ?4, header = ?5,
            settings = CASE WHEN json_extract(settings, '$.checked') IS NULL
                AND json_extract(settings, '$.tools') IS NOT json_extract(?6, '$.tools')
                THEN json_set(settings, '$.context', json_extract(?6, '$.context'),
                    '$.tools', json(IIF(json_extract(?6, '$.tools') = 1, 'true', 'false')))
                ELSE settings END";
        let moved = self.under_another_name(key, file, size)?;
        self.conn.execute(sql, params![key, engine, file, size, header, record]).map_err(err)?;
        let Some((settings, load_ms, memory, tested)) = moved else { return Ok(()) };
        let sql = "UPDATE models SET settings = ?2, load_ms = ?3, memory = ?4, tested = ?5 WHERE key = ?1";
        self.conn.execute(sql, params![key, settings, load_ms, memory, tested]).map(drop).map_err(err)
    }

    /// What was saved for this very file under another key, if `key` isn't already its own. A
    /// model's key gets its account in front while another has its name, so it can change.
    fn under_another_name(&self, key: &str, file: &str, size: u64) -> Result<Option<Measures>> {
        let sql =
            "WITH known AS (SELECT *, IIF(json_valid(file), json_extract(file, '$.file'), file) AS path FROM models),
                want AS (SELECT IIF(json_valid(?2), json_extract(?2, '$.file'), ?2) AS path)
            SELECT settings, load_ms, memory, tested FROM known WHERE path = (SELECT path FROM want) AND size = ?3
                AND NOT EXISTS (SELECT 1 FROM known WHERE key = ?1 AND path = (SELECT path FROM want))
            ORDER BY json_extract(settings, '$.checked') IS NULL, tested DESC LIMIT 1";
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?));
        self.conn.query_row(sql, params![key, file, size], row).optional().map_err(err)
    }

    /// Moves what holds a model's old key to the key its file is listed under now: a key gets its
    /// account in front only while another model has its name. Chats kept the old one, so they
    /// showed it raw and missed the model's helper (31 Dec). Your default moves too, and what was
    /// measured, if the new key has nothing measured. A key still listed is left alone.
    pub fn follow_renamed(&self, listed: &[&str]) -> Result<()> {
        let pairs =
            "WITH known AS (SELECT key, json_extract(file, '$.file') AS path FROM models WHERE json_valid(file)),
                now AS (SELECT value AS key FROM json_each(?1))
            SELECT a.key, b.key FROM known a JOIN known b ON a.path = b.path
                WHERE a.key NOT IN (SELECT key FROM now) AND b.key IN (SELECT key FROM now)";
        let mut q = self.conn.prepare(pairs).map_err(err)?;
        let row = |r: &rusqlite::Row| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?));
        let listed = serde_json::to_string(listed).map_err(err)?;
        let renamed = q.query_map([listed], row).map_err(err)?.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?;
        for (old, new) in renamed {
            for sql in [
                "UPDATE chats SET model = ?2 WHERE model = ?1",
                "UPDATE messages SET model = ?2 WHERE model = ?1",
                "UPDATE settings SET value = ?2 WHERE value = ?1 AND key IN ('default_model', 'default_pick')",
                "UPDATE models SET (load_ms, memory, tested, settings) = (SELECT o.load_ms, o.memory, o.tested,
                    json_patch(models.settings, json_object('speed', json_extract(o.settings, '$.speed'),
                    'measured_at', json_extract(o.settings, '$.measured_at'),
                    'helped', json(IIF(json_extract(o.settings, '$.helped') = 1, 'true', 'false'))))
                    FROM models o WHERE o.key = ?1) WHERE key = ?2 AND tested IS NULL",
            ] {
                self.conn.execute(sql, [&old, &new]).map_err(err)?;
            }
        }
        Ok(())
    }

    /// How long a model took to load last time, in thousandths of a second.
    pub fn load_ms(&self, key: &str) -> Result<Option<u64>> {
        let q = self.conn.query_row("SELECT load_ms FROM models WHERE key = ?1", [key], |r| r.get(0));
        Ok(q.optional().map_err(err)?.flatten())
    }

    /// A model's test-task score. It decides trust from then on: 2 in 3 or better gets 32k
    /// context and tools, worse gets 8k and none. False if the model isn't saved.
    pub fn checked(&self, key: &str, passed: u32, of: u32) -> Result<bool> {
        let trusted = crate::task::ready(&crate::proto::Checked { passed, of });
        let sql = "UPDATE models SET settings = json_set(settings, '$.checked', json_object('passed', ?2, 'of', ?3),
            '$.context', ?4, '$.tools', json(?5)) WHERE key = ?1";
        let (context, tools) = if trusted { (32768, "true") } else { (8192, "false") };
        let n = self.conn.execute(sql, params![key, passed, of, context, tools]).map_err(err)?;
        Ok(n == 1)
    }

    /// The context a model loads with from now on.
    pub fn set_context(&self, key: &str, context: u32) -> Result<()> {
        let sql = "UPDATE models SET settings = json_set(settings, '$.context', ?2) WHERE key = ?1";
        self.conn.execute(sql, params![key, context]).map(drop).map_err(err)
    }

    /// A model's engine, file, size, header facts and settings record, as saved.
    pub fn model(&self, key: &str) -> Result<Option<ModelRow>> {
        let sql = "SELECT engine, file, size, header, settings FROM models WHERE key = ?1";
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
        self.conn.query_row(sql, [key], row).optional().map_err(err)
    }

    /// What a successful load measured. Speed, in tokens per second, the context the memory was
    /// measured at, and whether a helper was loaded too go in the record.
    pub fn measured(&self, key: &str, m: &crate::engine::Measured, context: u32, helped: bool) -> Result<()> {
        let sql = "UPDATE models SET load_ms = ?2, memory = ?3, tested = ?4, settings = json_set(settings,
            '$.speed', round(?5, 1), '$.measured_at', ?6, '$.helped', json(IIF(?7, 'true', 'false'))) WHERE key = ?1";
        let row = params![key, m.load_ms, m.memory, now(), m.speed, context, helped];
        self.conn.execute(sql, row).map(drop).map_err(err)
    }

    /// The memory a model's last load measured, if it has loaded.
    pub fn memory_of(&self, key: &str) -> Result<Option<u64>> {
        let q = self.conn.query_row("SELECT memory FROM models WHERE key = ?1", [key], |r| r.get(0));
        Ok(q.optional().map_err(err)?.flatten())
    }

    /// Saves the chosen engine's fingerprint as trusted, and Localsmith's copy of it that runs
    /// ("" before copies). Only choosing the engine does this.
    pub fn trust_engine(&self, fingerprint: &str, copy: &str) -> Result<()> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO settings VALUES ('engine_trusted', ?1), ('engine_copy', ?2),
                 ('engine_skipped', '')",
                [fingerprint, copy],
            )
            .map_err(err)?;
        let what = fingerprint.get(..12).map_or("the built-in one".into(), |f| format!("fingerprint {f}"));
        self.log("engine", &format!("engine chosen; {what}"))
    }

    // ---- Settings ----

    pub fn settings(&self) -> Result<Vec<(String, String)>> {
        SETTINGS.iter().map(|(k, _)| Ok((k.to_string(), self.setting(k)?))).collect()
    }

    pub fn setting(&self, key: &str) -> Result<String> {
        let default =
            SETTINGS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v).ok_or_else(|| format!("no setting {key:?}"))?;
        let saved: Option<String> = self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .map_err(err)?;
        Ok(saved.unwrap_or_else(|| default.to_string()))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.setting(key)?;
        let fits = match key {
            "default_effort" => word::<Effort>(value).is_some(),
            "busy_files" | "tool_folders" => value.len() <= 4000,
            "engine_program" => value.is_empty() || value.starts_with('/') && value.len() <= 1000,
            "engine_trusted" | "engine_copy" => return Err("the engine is trusted by choosing it".into()),
            "engine_skipped" => value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit()),
            "neo_accepted" => return Err("neo's changed tools are accepted by turning Browser on".into()),
            "neo_port" => value.parse::<u16>().is_ok_and(|p| p >= 1024),
            _ => !value.trim().is_empty() && value.len() <= 200,
        };
        if !fits {
            return Err(format!("{value:?} isn't allowed for {key}"));
        }
        self.conn.execute("INSERT OR REPLACE INTO settings VALUES (?1, ?2)", params![key, value]).map_err(err)?;
        if key == "default_model" {
            self.conn.execute("DELETE FROM settings WHERE key = 'default_pick'", []).map_err(err)?;
        }
        self.log("setting", &format!("{key} changed"))
    }

    /// The model new chats use: what the last look at this Mac's models picked for your
    /// `default_model`, "" if it found none. Before a look, your `default_model` itself.
    pub fn default_model(&self) -> Result<String> {
        let sql = "SELECT value FROM settings WHERE key = 'default_pick'";
        let pick = self.conn.query_row(sql, [], |r| r.get(0)).optional().map_err(err)?;
        pick.map_or_else(|| self.setting("default_model"), Ok)
    }

    pub fn set_default_pick(&self, model: &str) -> Result<()> {
        let sql = "INSERT OR REPLACE INTO settings VALUES ('default_pick', ?1)";
        self.conn.execute(sql, [model]).map(drop).map_err(err)
    }
}

// Used from Stage 2.4 and 2.5.
#[cfg_attr(not(test), allow(dead_code))]
impl Db {
    // ---- Secrets and undo copies (GUARDRAILS sections 8 and 17) ----

    /// The project switch "Commands may read .env files". Turning it on stops browsing in every
    /// chat of the project for good. Turning it off leaves it at 2 until you confirm the warning,
    /// so new chats can't browse until then.
    pub fn set_env(&self, project: Id, on: bool) -> Result<()> {
        if on {
            self.conn.execute("UPDATE projects SET env_on = 1 WHERE id = ?1", [project]).map_err(err)?;
            let sql = "UPDATE chats SET read_secret = 1, browser = 0 WHERE project = ?1";
            self.conn.execute(sql, [project]).map_err(err)?;
        } else {
            let sql = "UPDATE projects SET env_on = 2 WHERE id = ?1 AND env_on = 1";
            // Chats made or moved here while it was on may hold a value too.
            if self.conn.execute(sql, [project]).map_err(err)? > 0 {
                let sql = "UPDATE chats SET read_secret = 1, browser = 0 WHERE project = ?1";
                self.conn.execute(sql, [project]).map_err(err)?;
            }
        }
        self.log("env", &format!("project {project}: commands may read .env {}", if on { "on" } else { "off" }))
    }

    /// You confirmed copies may remain in project files: new chats may browse again.
    pub fn confirm_env_off(&self, project: Id) -> Result<()> {
        self.conn.execute("UPDATE projects SET env_on = 0 WHERE id = ?1 AND env_on = 2", [project]).map_err(err)?;
        Ok(())
    }

    /// The chat read a secret, so it can never browse again.
    /// The fingerprint of `path` as this chat last read, created or edited it (section 7).
    pub fn read_seen(&self, chat: Id, path: &str) -> Result<Option<String>> {
        let text: String =
            self.conn.query_row("SELECT reads FROM chats WHERE id = ?1", [chat], |r| r.get(0)).map_err(err)?;
        let seen: BTreeMap<String, String> = serde_json::from_str(&text).map_err(err)?;
        Ok(seen.get(path.trim_start_matches("./")).cloned())
    }

    pub fn set_read(&self, chat: Id, path: &str, fingerprint: &str) -> Result<()> {
        let sql = "UPDATE chats SET reads = json_set(reads, '$.' || json_quote(?2), ?3) WHERE id = ?1";
        self.conn.execute(sql, params![chat, path.trim_start_matches("./"), fingerprint]).map(|_| ()).map_err(err)
    }

    pub fn mark_secret_read(&self, chat: Id) -> Result<()> {
        self.conn.execute("UPDATE chats SET read_secret = 1, browser = 0 WHERE id = ?1", [chat]).map_err(err)?;
        Ok(())
    }

    /// Whether a chat may not browse: it read a secret, or its project's switch is on or not yet
    /// confirmed off. An unknown chat may not.
    pub fn no_browsing(&self, chat: Id) -> Result<bool> {
        let sql = "SELECT c.read_secret != 0 OR IFNULL(p.env_on, 0) != 0
                   FROM chats c LEFT JOIN projects p ON p.id = c.project WHERE c.id = ?1";
        let found = self.conn.query_row(sql, [chat], |r| r.get::<_, bool>(0)).optional().map_err(err)?;
        Ok(found.unwrap_or(true))
    }

    /// Turns browsing on or off for a chat. On is refused, in the same step as the check, for a
    /// chat that may not browse.
    pub fn set_browsing(&self, chat: Id, on: bool) -> Result<()> {
        self.exists(chat)?;
        let sql = "UPDATE chats SET browser = ?2 WHERE id = ?1 AND (?2 = 0 OR (read_secret = 0 AND NOT EXISTS
                   (SELECT 1 FROM projects p WHERE p.id = chats.project AND p.env_on != 0)))";
        if self.conn.execute(sql, params![chat, on]).map_err(err)? == 0 {
            return Err(NO_BROWSING.into());
        }
        self.log("browser", &format!("chat {chat}: browsing {}", if on { "on" } else { "off" }))
    }

    /// Whether the chat browses now: it's on, and still may be.
    pub fn browsing(&self, chat: Id) -> Result<bool> {
        let on: bool =
            self.conn.query_row("SELECT browser FROM chats WHERE id = ?1", [chat], |r| r.get(0)).map_err(err)?;
        Ok(on && !self.no_browsing(chat)?)
    }

    /// The sites you approved in this chat, each with whether ordinary clicks there are allowed.
    pub fn sites(&self, chat: Id) -> Result<BTreeMap<String, bool>> {
        let json: String =
            self.conn.query_row("SELECT sites FROM chats WHERE id = ?1", [chat], |r| r.get(0)).map_err(err)?;
        serde_json::from_str(&json).map_err(err)
    }

    /// You approved a site for this chat: to read, or also for ordinary clicks, never fewer.
    pub fn approve_site(&self, chat: Id, site: &str, clicks: bool) -> Result<()> {
        let mut sites = self.sites(chat)?;
        let was = sites.get(site).copied();
        if was.is_some_and(|c| c || !clicks) {
            return Ok(());
        }
        sites.insert(site.into(), clicks);
        let json = serde_json::to_string(&sites).map_err(err)?;
        self.conn.execute("UPDATE chats SET sites = ?2 WHERE id = ?1", params![chat, json]).map_err(err)?;
        self.log(
            "browser",
            &format!("chat {chat}: {site} approved{}", if clicks { ", with ordinary clicks" } else { "" }),
        )
    }

    /// Whether a file came with any of your messages. In Recents its text stays with the message.
    pub fn has_files(&self, chat: Id) -> Result<bool> {
        let sql = "SELECT EXISTS (SELECT 1 FROM messages WHERE chat = ?1 AND role = 'you' AND output IS NOT NULL)";
        self.conn.query_row(sql, [chat], |r| r.get(0)).map_err(err)
    }

    /// What you wrote in this chat, for telling an address you typed from one the model made up.
    pub fn yours(&self, chat: Id) -> Result<Vec<String>> {
        let mut q = self.conn.prepare("SELECT text FROM messages WHERE chat = ?1 AND role = 'you'").map_err(err)?;
        q.query_map([chat], |r| r.get(0)).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// You saw how neo's tools changed and accepted them, by fingerprint.
    pub fn accept_neo(&self, fingerprint: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO settings VALUES ('neo_accepted', ?1)", [fingerprint]).map_err(err)?;
        self.log("browser", &format!("neo's changed tools accepted; fingerprint {fingerprint:.12}"))
    }

    /// Records an undo copy, kept 24 hours. `before` and `after` are fingerprints.
    pub fn add_copy(&self, message: Id, path: &str, op: &str, fp: (&str, &str), file: Option<&str>) -> Result<()> {
        let sql = r#"INSERT INTO copies (message, path, op, "before", "after", file, expires) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#;
        let row = params![message, path, op, fp.0, fp.1, file, now() + DAY];
        self.conn.execute(sql, row).map(|_| ()).map_err(err)
    }

    /// Whether this message already knows how the file was before it: a copy, or a record that
    /// it didn't exist. One copy per file per message, so a file the agent made is never copied.
    pub fn has_copy(&self, message: Id, path: &str) -> Result<bool> {
        let sql = "SELECT 1 FROM copies WHERE message = ?1 AND path = ?2 LIMIT 1";
        Ok(self.conn.query_row(sql, params![message, path], |_| Ok(())).optional().map_err(err)?.is_some())
    }

    /// The checkpoint your message started (ARCHITECTURE section 10): for each file and folder
    /// the task changed, in order, how it was before (its first record) and the last version
    /// the agent left. A late save found later counts as the last version, and the copy is then
    /// expected to hold it.
    pub fn checkpoint(&self, message: Id) -> Result<Vec<Point>> {
        let sql = r#"SELECT path, op, IFNULL("before", ''), IFNULL("after", ''), file FROM copies
                     WHERE message = ?1 ORDER BY id"#;
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let mut points: Vec<Point> = vec![];
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
        for r in q.query_map([message], row).map_err(err)? {
            let (path, op, before, after, file): (String, String, String, String, Option<String>) = r.map_err(err)?;
            match points.iter_mut().find(|p| p.path == path) {
                Some(p) if op == "late" => (p.after, p.expect) = (after.clone(), after),
                Some(p) => p.after = after,
                None => points.push(Point { expect: before.clone(), path, op, before, after, copy: file }),
            }
        }
        Ok(points)
    }

    /// Every file and folder changed from `message` on, in this chat (undo to here, Backend 2
    /// section 8): how it was before the first change, from that change's record, and the
    /// last version the agent (or an undo) left. A message's own copies may be gone after 24 hours.
    pub fn undo_points(&self, chat: Id, message: Id) -> Result<Vec<Point>> {
        let sql = "SELECT DISTINCT c.message FROM copies c JOIN messages m ON m.id = c.message
                   WHERE m.chat = ?1 AND c.message >= ?2 ORDER BY c.message";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let ids: Vec<Id> = q
            .query_map(params![chat, message], |r| r.get(0))
            .map_err(err)?
            .collect::<rusqlite::Result<_>>()
            .map_err(err)?;
        let mut all: Vec<Point> = vec![];
        for id in ids {
            for p in self.checkpoint(id)? {
                match all.iter_mut().find(|a| a.path == p.path) {
                    Some(a) => a.after = p.after,
                    None => all.push(p),
                }
            }
        }
        Ok(all)
    }

    /// A line in the chat between messages, such as "Undid to here". Its row.
    pub fn add_divider(&self, chat: Id, text: &str) -> Result<Id> {
        let sql = "INSERT INTO messages (chat, role, text, state, created) VALUES (?1, 'divider', ?2, 'done', ?3)";
        self.conn.execute(sql, params![chat, text, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// Undo copies past their 24 hours at `at` (Backend 2 section 8): row, chat and file name.
    pub fn expired_copies(&self, at: u64) -> Result<Vec<(Id, Id, String)>> {
        let sql = "SELECT c.id, m.chat, c.file FROM copies c JOIN messages m ON m.id = c.message
                   WHERE c.file IS NOT NULL AND c.expires <= ?1";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let rows = q.query_map([at], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// The copy's file was removed: its record stays, so undo says the copy is gone.
    pub fn copy_gone(&self, row: Id) -> Result<()> {
        self.conn.execute("UPDATE copies SET file = NULL WHERE id = ?1", [row]).map(|_| ()).map_err(err)
    }

    /// Every chat, and the undo copy files records still name, as "chat/file".
    pub fn kept_copies(&self) -> Result<(Vec<Id>, Vec<String>)> {
        let mut q = self.conn.prepare("SELECT id FROM chats").map_err(err)?;
        let chats = q.query_map([], |r| r.get(0)).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
        let sql = "SELECT m.chat || '/' || c.file FROM copies c JOIN messages m ON m.id = c.message
                   WHERE c.file IS NOT NULL";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let files = q.query_map([], |r| r.get(0)).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)?;
        Ok((chats, files))
    }

    pub fn delete_message(&self, message: Id) -> Result<()> {
        self.conn.execute("DELETE FROM messages WHERE id = ?1", [message]).map(|_| ()).map_err(err)
    }

    /// The chat a message is in.
    pub fn chat_of(&self, message: Id) -> Result<Id> {
        let sql = "SELECT chat FROM messages WHERE id = ?1";
        self.conn
            .query_row(sql, [message], |r| r.get(0))
            .optional()
            .map_err(err)?
            .ok_or_else(|| "no such message".into())
    }

    // ---- Modes, approvals and "always allow" (GUARDRAILS sections 6 and 11) ----

    /// The chat's mode; only your click in the app changes it, through `chat.set`.
    pub fn mode(&self, chat: Id) -> Result<Mode> {
        let sql = "SELECT mode FROM chats WHERE id = ?1";
        let m: String =
            self.conn.query_row(sql, [chat], |r| r.get(0)).optional().map_err(err)?.ok_or("no such chat")?;
        Ok(MODES.iter().find(|(w, _)| *w == m).map_or(Mode::Manual, |(_, mode)| *mode))
    }

    pub fn set_mode(&self, chat: Id, mode: Mode) -> Result<()> {
        self.exists(chat)?;
        let word = MODES.iter().find(|(_, m)| *m == mode).map_or("manual", |(w, _)| w);
        self.conn.execute("UPDATE chats SET mode = ?1 WHERE id = ?2", params![word, chat]).map(|_| ()).map_err(err)
    }

    /// An approval waiting for you, saved so a crash denies it (`recover`). Its row.
    pub fn wait_action(&self, message: Id, project: Option<Id>, kind: &str, target: &str, fp: &str) -> Result<Id> {
        let sql = "INSERT INTO actions (message, project, kind, target, fingerprint, state, started)
                   VALUES (?1, ?2, ?3, ?4, ?5, 'waiting', ?6)";
        self.conn.execute(sql, params![message, project, kind, target, fp, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// The approval ended: `allowed` or `denied`. Only a waiting one changes. What then happens
    /// is saved on its own row (`start_action`).
    pub fn end_wait(&self, action: Id, allowed: bool) -> Result<bool> {
        let sql = "UPDATE actions SET state = ?1, ended = ?2 WHERE id = ?3 AND state = 'waiting'";
        let state = if allowed { "allowed" } else { "denied" };
        Ok(self.conn.execute(sql, params![state, now(), action]).map_err(err)? == 1)
    }

    /// "Starting", saved before a change happens (Backend 1 section 6), on the tool row it
    /// belongs to, with the file's fingerprints before and after ("" for no file). Its row.
    pub fn start_action(&self, row: Id, project: Option<Id>, kind: &str, target: &str, fp: (&str, &str)) -> Result<Id> {
        let sql = "INSERT INTO actions (message, project, kind, target, state, \"before\", \"after\", started)
                   VALUES (?1, ?2, ?3, ?4, 'starting', ?5, ?6, ?7)";
        self.conn.execute(sql, params![row, project, kind, target, fp.0, fp.1, now()]).map_err(err)?;
        Ok(self.conn.last_insert_rowid() as Id)
    }

    /// The change ended: `done` or `failed`, with a few words, and the files a command changed.
    pub fn end_action(&self, action: Id, state: &str, result: &str, changed: &[String]) -> Result<()> {
        let changed = (!changed.is_empty()).then(|| serde_json::to_string(changed).unwrap_or_default());
        let sql = "UPDATE actions SET state = ?2, result = ?3, output = IFNULL(?5, output), ended = ?4 WHERE id = ?1";
        self.conn.execute(sql, params![action, state, result, now(), changed]).map(|_| ()).map_err(err)
    }

    /// What a task changed and ran, from the app's records: the undo copies saved under it, and
    /// the commands on its tool rows. A chat runs one task at a time, so every tool row after
    /// your message is this task's, even after another message of yours queued behind it.
    pub fn evidence_of(&self, chat: Id, task: Id) -> Result<(Vec<FileChange>, Vec<RanCommand>)> {
        let mut files: Vec<FileChange> = vec![];
        let mut add = |path: String, how: &str| match files.iter_mut().find(|f| f.path == path) {
            Some(f) if !f.how.ends_with(how) => f.how = format!("{}, then {how}", f.how),
            Some(_) => {}
            None => files.push(FileChange { path, how: how.into() }),
        };
        let sql = "SELECT path, op FROM copies WHERE message = ?1 AND op != 'folder' ORDER BY id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        for r in q.query_map([task], |r| Ok((r.get(0)?, r.get::<_, String>(1)?))).map_err(err)? {
            let (path, op) = r.map_err(err)?;
            add(path, if op == "late" { "your late save put back" } else { &op });
        }
        let sql = "SELECT IFNULL(a.target, ''), a.state, IFNULL(a.result, ''), IFNULL(a.output, '[]') FROM actions a
                   JOIN messages t ON t.id = a.message WHERE t.chat = ?1 AND t.role = 'tool' AND t.id > ?2
                   AND a.kind = 'command' ORDER BY a.id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get(2)?, r.get::<_, String>(3)?));
        let mut commands = vec![];
        for r in q.query_map(params![chat, task], row).map_err(err)? {
            let (command, state, end, changed) = r.map_err(err)?;
            for path in serde_json::from_str::<Vec<String>>(&changed).unwrap_or_default() {
                add(path, "by a command");
            }
            commands.push(RanCommand { command, end, ok: state == "done" });
        }
        // A change the core stopped during, found done at the next start, though its undo copy
        // was never recorded.
        let sql = "SELECT a.target, a.kind FROM actions a JOIN messages t ON t.id = a.message WHERE t.chat = ?1
                   AND t.id > ?2 AND t.role = 'tool' AND a.state = 'happened' AND a.kind != 'command' ORDER BY a.id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        for r in q.query_map(params![chat, task], |r| Ok((r.get(0)?, r.get::<_, String>(1)?))).map_err(err)? {
            let (path, kind): (String, String) = r.map_err(err)?;
            if !files.iter().any(|f| f.path == path) {
                let done = match kind.as_str() {
                    "create" => "created",
                    "delete" => "deleted",
                    _ => "edited",
                };
                files.push(FileChange { path, how: format!("{done} as the core stopped") });
            }
        }
        Ok((files, commands))
    }

    /// What a task did, in order: each change's kind, target, result and files, for telling
    /// whether files changed after its tests ran.
    pub fn acts(&self, chat: Id, task: Id) -> Result<Vec<Act>> {
        let sql = "SELECT a.kind, IFNULL(a.target, ''), IFNULL(a.result, ''), IFNULL(a.output, '[]') FROM actions a
                   JOIN messages t ON t.id = a.message WHERE t.chat = ?1 AND t.role = 'tool' AND t.id > ?2
                   AND (a.kind IN ('command', 'install') OR a.state IN ('done', 'happened')) ORDER BY a.id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let row = |r: &rusqlite::Row| {
            let files = serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default();
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, files))
        };
        q.query_map(params![chat, task], row).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// Saves a finished task's evidence line on your message.
    pub fn save_evidence(&self, task: Id, e: &Evidence) -> Result<()> {
        let json = serde_json::to_string(e).map_err(|e| e.to_string())?;
        let sql = "UPDATE messages SET evidence = ?2 WHERE id = ?1 AND role = 'you'";
        self.conn.execute(sql, params![task, json]).map(|_| ()).map_err(err)
    }

    /// The chat's latest task and its evidence line, if it has one.
    pub fn latest_evidence(&self, chat: Id) -> Result<Option<(Id, Evidence)>> {
        let sql =
            format!("SELECT m.id, m.evidence FROM messages m WHERE m.chat = ?1 AND m.role = 'you' AND {LAST_TASK}");
        let row = |r: &rusqlite::Row| Ok((r.get(0)?, r.get::<_, Option<String>>(1)?));
        let found: Option<(Id, Option<String>)> = self.conn.query_row(&sql, [chat], row).optional().map_err(err)?;
        Ok(found.and_then(|(id, e)| Some((id, serde_json::from_str(&e?).ok()?))))
    }

    /// Tasks a crash interrupted that have no evidence line yet: (chat, message).
    pub fn interrupted_unproven(&self) -> Result<Vec<(Id, Id)>> {
        let sql = "SELECT chat, id FROM messages WHERE role = 'you' AND state = 'interrupted' AND evidence IS NULL";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// Changes saved as "starting" that never ended, because the core stopped.
    pub fn unfinished(&self) -> Result<Vec<Unfinished>> {
        let sql = "SELECT a.id, a.message, a.kind, IFNULL(a.target, ''), IFNULL(a.\"before\", ''),
                     IFNULL(a.\"after\", ''), p.path, p.file_id
                   FROM actions a LEFT JOIN projects p ON p.id = a.project WHERE a.state = 'starting' ORDER BY a.id";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let row = |r: &rusqlite::Row| {
            let project = r.get::<_, Option<String>>(6)?.zip(r.get::<_, Option<String>>(7)?);
            Ok(Unfinished {
                action: r.get(0)?,
                row: r.get(1)?,
                kind: r.get(2)?,
                target: r.get(3)?,
                fp: (r.get(4)?, r.get(5)?),
                project,
            })
        };
        q.query_map([], row).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// What a crash check found: on the action, and added to its tool row for you and the model.
    pub fn settle(&self, u: &Unfinished, state: &str, note: &str) -> Result<()> {
        self.end_action(u.action, state, note, &[])?;
        let sql = "UPDATE messages SET text = text || ' · the core stopped: ' || ?2,
                   output = json_set(output, '$.result', ?3) WHERE id = ?1 AND role IN ('tool', 'divider')";
        let result = format!("The core stopped during this call, and {note}. Check before doing it again.");
        self.conn.execute(sql, params![u.row, note, result]).map(|_| ()).map_err(err)
    }

    pub fn rules(&self, project: Id) -> Result<Vec<Rule>> {
        let sql = "SELECT rules FROM projects WHERE id = ?1";
        let text: String = self.conn.query_row(sql, [project], |r| r.get(0)).map_err(err)?;
        serde_json::from_str(&text).map_err(err)
    }

    /// Mission Control's tasks (F19): approvals waiting; tasks queued or running; each chat's
    /// latest task if it failed or was interrupted; each chat's latest task done in the last 7 days.
    pub fn mission_tasks(&self) -> Result<[Vec<MissionTask>; 4]> {
        const LIVE: &str = "('queued', 'loading', 'working', 'waiting')";
        let tasks = "SELECT m.chat, m.id, c.title, c.project, m.state, ";
        let from = "FROM messages m JOIN chats c ON c.id = m.chat WHERE m.role = 'you' AND ";
        let week = now().saturating_sub(7 * DAY);
        let sqls = [
            "SELECT m.chat, m.id, c.title, c.project, a.state, IFNULL(a.started, m.created), a.id, NULL FROM actions a
             JOIN messages m ON m.id = a.message JOIN chats c ON c.id = m.chat WHERE a.state = 'waiting' ORDER BY a.id"
                .to_string(),
            format!("{tasks}m.created, NULL, NULL {from}m.state IN {LIVE} ORDER BY m.id"),
            format!(
                "{tasks}c.updated, NULL, NULL {from}m.state IN ('failed', 'interrupted') AND {LAST_TASK} ORDER BY c.updated DESC"
            ),
            format!(
                "{tasks}c.updated, NULL, m.evidence {from}m.state = 'done' AND {LAST_TASK} AND c.updated >= {week} ORDER BY c.updated DESC"
            ),
        ];
        let read = |sql: &String| -> Result<Vec<MissionTask>> {
            let mut q = self.conn.prepare(sql).map_err(err)?;
            let row = |r: &rusqlite::Row| {
                Ok(MissionTask {
                    chat: r.get(0)?,
                    message: r.get(1)?,
                    title: r.get(2)?,
                    project: r.get(3)?,
                    state: r.get(4)?,
                    at: r.get(5)?,
                    approval: r.get(6)?,
                    did: r.get::<_, Option<String>>(7)?.and_then(|e| crate::mission::did(&e)),
                })
            };
            q.query_map([], row).map_err(err)?.collect::<rusqlite::Result<_>>().map_err(err)
        };
        Ok([read(&sqls[0])?, read(&sqls[1])?, read(&sqls[2])?, read(&sqls[3])?])
    }

    /// You opened the chat: what's in it now counts as seen.
    pub fn mark_seen(&self, chat: Id) -> Result<()> {
        self.conn.execute("UPDATE chats SET seen = ?2 WHERE id = ?1", params![chat, now()]).map(|_| ()).map_err(err)
    }

    /// Chats with a message newer than when you last opened them.
    pub fn unseen_chats(&self) -> Result<BTreeSet<Id>> {
        let sql =
            "SELECT c.id FROM chats c WHERE (SELECT MAX(created) FROM messages WHERE chat = c.id) > IFNULL(c.seen, 0)";
        let mut q = self.conn.prepare(sql).map_err(err)?;
        let rows = q.query_map([], |r| r.get(0)).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// Each project's `Activity`. The reply is the last text after the latest chat's last task.
    pub fn project_activity(&self) -> Result<BTreeMap<Id, Activity>> {
        let newest = "FROM messages m JOIN chats c ON c.id = m.chat WHERE c.project = p.id AND m.role = 'check'
                      ORDER BY m.id DESC LIMIT 1";
        let reply = format!(
            "SELECT r.text FROM messages r WHERE r.chat = l.id AND r.role = 'agent' AND
             r.id > (SELECT m.id FROM messages m WHERE m.chat = l.id AND m.state = 'done' AND {LAST_TASK})
             ORDER BY r.id DESC LIMIT 1"
        );
        let sql = format!(
            "SELECT p.id, IFNULL(l.updated, 0), (SELECT m.created {newest}), (SELECT m.state = 'failed' {newest}),
             IFNULL(l.title, ''), IFNULL(l.tasks, ''), IFNULL(({reply}), '') FROM projects p LEFT JOIN chats l
             ON l.id = (SELECT id FROM chats WHERE project = p.id ORDER BY updated DESC, id DESC LIMIT 1)"
        );
        let mut q = self.conn.prepare(&sql).map_err(err)?;
        let row = |r: &rusqlite::Row| {
            let check: (Option<u64>, Option<bool>) = (r.get(2)?, r.get(3)?);
            let (title, tasks, reply) = (r.get(4)?, r.get(5)?, r.get(6)?);
            Ok((r.get(0)?, Activity { updated: r.get(1)?, check: check.0.zip(check.1), title, tasks, reply }))
        };
        let rows = q.query_map([], row).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// The last Run tests in each project, as saved (JSON).
    pub fn project_tests(&self) -> Result<BTreeMap<Id, String>> {
        let mut q = self.conn.prepare("SELECT id, tests FROM projects WHERE tests IS NOT NULL").map_err(err)?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn set_project_tests(&self, project: Id, tests: &str) -> Result<()> {
        let sql = "UPDATE projects SET tests = ?2 WHERE id = ?1";
        self.conn.execute(sql, params![project, tests]).map(|_| ()).map_err(err)
    }

    /// What you hid in Mission Control (JSON: key to until), kept beside the settings but not one
    /// of them, so it never shows in Settings.
    pub fn hidden(&self) -> Result<String> {
        let sql = "SELECT value FROM settings WHERE key = 'mission.hidden'";
        let saved: Option<String> = self.conn.query_row(sql, [], |r| r.get(0)).optional().map_err(err)?;
        Ok(saved.unwrap_or_else(|| "{}".into()))
    }

    pub fn set_hidden(&self, json: &str) -> Result<()> {
        let sql = "INSERT INTO settings (key, value) VALUES ('mission.hidden', ?1)
                   ON CONFLICT(key) DO UPDATE SET value = excluded.value";
        self.conn.execute(sql, [json]).map(|_| ()).map_err(err)
    }

    /// Each project's last git facts for Mission Control, as saved (JSON).
    pub fn mission_git(&self) -> Result<BTreeMap<Id, String>> {
        let mut q = self.conn.prepare("SELECT id, mission FROM projects WHERE mission IS NOT NULL").map_err(err)?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn set_mission_git(&self, project: Id, facts: &str) -> Result<()> {
        self.conn
            .execute("UPDATE projects SET mission = ?1 WHERE id = ?2", params![facts, project])
            .map(|_| ())
            .map_err(err)
    }

    /// Removes the rule for one exact command, in one step, so a task marking another rule used
    /// at the same moment can't bring it back from an older list.
    pub fn forget_rule(&self, project: Id, command: &str) -> Result<()> {
        let sql = "UPDATE projects SET rules = (SELECT json_group_array(json(value)) FROM json_each(rules)
                   WHERE json_extract(value, '$.command') != ?2) WHERE id = ?1";
        self.conn.execute(sql, params![project, command]).map_err(err)?;
        self.log("project", &format!("project {project}: an always-allowed command removed"))
    }

    /// Marks a rule used now, if it's still there (you may have just removed it).
    pub fn use_rule(&self, project: Id, rule: &Rule) -> Result<()> {
        let sql = "UPDATE projects SET rules = (SELECT json_group_array(json(CASE
                       WHEN json_extract(value, '$.command') = ?2 AND json_extract(value, '$.sandbox') = ?3
                       THEN json_set(value, '$.used', ?4) ELSE value END)) FROM json_each(rules)) WHERE id = ?1";
        self.conn.execute(sql, params![project, rule.command, rule.sandbox, now()]).map(|_| ()).map_err(err)
    }

    /// Saves the project's rules, dropping any unused for 30 days.
    pub fn set_rules(&self, project: Id, rules: &[Rule]) -> Result<()> {
        let text = serde_json::to_string(&kept(rules.to_vec())).map_err(err)?;
        self.conn
            .execute("UPDATE projects SET rules = ?1 WHERE id = ?2", params![text, project])
            .map(|_| ())
            .map_err(err)
    }
}

/// Rules used in the last 30 days (GUARDRAILS section 11).
fn kept(rules: Vec<Rule>) -> Vec<Rule> {
    rules.into_iter().filter(|r| now().saturating_sub(r.used) <= RULE_SECS).collect()
}

/// A change that started and never ended: its row, tool row, kind, path, fingerprints before
/// and after, and its project's folder and saved identity.
pub struct Unfinished {
    pub action: Id,
    pub row: Id,
    pub kind: String,
    pub target: String,
    pub fp: (String, String),
    pub project: Option<(String, String)>,
}

/// The modes as the database spells them.
const MODES: [(&str, Mode); 3] = [("manual", Mode::Manual), ("plan", Mode::Plan), ("accept_edits", Mode::AcceptEdits)];

/// A task to run: chat, message, model and effort.
pub type Task = (Id, Id, String, Option<Effort>);

/// A saved model: engine, file, size, header facts and settings record, as JSON where not plain.
pub type ModelRow = (String, String, u64, String, String);

/// A model's settings record, load time, memory and when it was measured.
type Measures = (String, Option<u64>, Option<u64>, Option<u64>);

/// Settings and their defaults: Inkling 2 Mini at low effort (REQUIREMENTS D31); if it can't run
/// here, `default_model()` is what new chats use. No engine is
/// chosen at first, so the one that comes with the app is used; `engine_trusted` is its folder's fingerprint and `engine_copy` the copy that
/// runs, saved only when it's chosen; `engine_skipped` a newer version you said Not now to.
const SETTINGS: &[(&str, &str)] = &[
    ("default_model", "inkling-2-mini"),
    ("default_effort", "low"),
    ("busy_files", ""),
    ("engine_program", ""),
    ("engine_trusted", ""),
    ("engine_copy", ""),
    ("engine_skipped", ""),
    ("tool_folders", ""),
    ("neo_port", "9010"),
    ("neo_accepted", ""),
];

fn connect(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;
         PRAGMA secure_delete = ON; PRAGMA cache_size = -2000;",
    )?;
    let ok: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
    if ok != "ok" {
        return Err(rusqlite::Error::InvalidQuery);
    }
    Ok(conn)
}

/// Damage, as opposed to a full disk or a missing permission, which must not set the file aside.
fn damaged(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    match e {
        rusqlite::Error::SqliteFailure(f, _) => matches!(f.code, DatabaseCorrupt | NotADatabase),
        rusqlite::Error::InvalidQuery => true, // quick_check found a problem
        _ => false,
    }
}

/// Renames a damaged database, with its side files, out of the way.
fn set_aside(dir: &Path) -> Result<PathBuf> {
    let kept = dir.join(format!("localsmith-damaged-{}.db", now()));
    std::fs::rename(dir.join(DB), &kept).map_err(err)?;
    for end in ["-wal", "-shm"] {
        let side = dir.join(format!("{DB}{end}"));
        if side.exists() {
            std::fs::rename(&side, format!("{}{end}", kept.display())).map_err(err)?;
        }
    }
    Ok(kept)
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// A lowercase word as one of the proto's word enums.
/// A saved step's tool and end. Rows saved before 19 Dec have no state: a refusal or a command's
/// non-zero exit code counts as failed, anything else as done.
fn step_info(tool: Option<String>, state: Option<&str>, result: Option<String>) -> StepInfo {
    let result = result.unwrap_or_default();
    let failed = result.starts_with("Refused:")
        || result.strip_prefix("The command ended with exit code ").is_some_and(|r| !r.starts_with("0."));
    let guess = if failed { StepState::Failed } else { StepState::Done };
    StepInfo { tool: tool.unwrap_or_default(), state: state.and_then(word).unwrap_or(guess) }
}

fn word<T: serde::de::DeserializeOwned>(w: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(w.to_string())).ok()
}

fn name<T: serde::Serialize>(e: T) -> String {
    serde_json::to_value(e).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

/// A new chat's name until the model gives a shorter one: your first line, at most 60 characters.
fn first_title(text: &str) -> String {
    first_line(text).chars().take(60).collect()
}

fn first_line(text: &str) -> &str {
    text.lines().find(|l| !l.trim().is_empty()).unwrap_or("New chat").trim()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A temporary folder, removed when dropped.
    pub struct Tmp(pub PathBuf);

    impl Tmp {
        pub fn new() -> Tmp {
            static N: AtomicU32 = AtomicU32::new(0);
            let n = N.fetch_add(1, Ordering::SeqCst);
            let p = std::env::temp_dir().join(format!("localsmith-test-{}-{n}-{}", std::process::id(), now()));
            std::fs::create_dir_all(&p).unwrap();
            Tmp(p)
        }
    }

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn fresh() -> (Tmp, Db) {
        let t = Tmp::new();
        let (db, opened) = Db::open(&t.0).unwrap();
        assert_eq!(opened, Opened::default());
        (t, db)
    }

    #[test]
    fn a_score_follows_its_file_when_another_model_of_its_name_comes_and_goes() {
        let (_t, db) = fresh();
        let found = |key: &str, file: &str, size| {
            let file = serde_json::json!({"file": file, "draft": null}).to_string();
            db.found(key, "llama", &file, size, "{}", r#"{"context":8192,"tools":false}"#).unwrap()
        };
        let score = |key: &str| {
            let saved: serde_json::Value = serde_json::from_str(&db.model(key).unwrap().unwrap().4).unwrap();
            (saved["checked"]["passed"].as_u64(), saved["context"].as_u64())
        };
        found("q", "/a.gguf", 1);
        db.checked("q", 28, 30).unwrap();
        found("a-q", "/a.gguf", 1); // another account's "q" arrives, so both get their account in front
        found("b-q", "/b.gguf", 2);
        assert_eq!((score("a-q"), score("b-q")), ((Some(28), Some(32768)), (None, Some(8192))));
        db.checked("b-q", 5, 30).unwrap();
        found("q", "/b.gguf", 2); // the first is deleted, so the other gets the plain name
        assert_eq!(score("q"), (Some(5), Some(8192)), "its own score, not the one saved under that name");
        db.checked("q", 25, 30).unwrap();
        found("q", "/b.gguf", 2);
        assert_eq!(score("q").0, Some(25), "later scores stay");
        found("q", "/new/b.gguf", 3);
        assert_eq!(score("q").0, Some(25), "as before, a new file under the same name keeps it");
    }

    #[test]
    fn chats_and_your_default_follow_a_model_whose_name_changed() {
        let (_t, db) = fresh();
        let file = |f: &str| serde_json::json!({"file": f, "draft": null}).to_string();
        let found = |key: &str, f: &str, size| db.found(key, "llama", &file(f), size, "{}", "{}").unwrap();
        found("a-q", "/a.gguf", 1);
        let m = crate::engine::Measured { load_ms: 20_000, memory: 16, speed: 31.4, low_memory: false, note: None };
        db.measured("a-q", &m, 32768, false).unwrap();
        db.set_setting("default_model", "a-q").unwrap();
        let (mine, _) = db.create_chat("x", Some("a-q"), None).unwrap();
        db.save_part(mine, None, "agent", "hi", "a-q").unwrap();
        let (other, _) = db.create_chat("y", Some("b-q"), None).unwrap();
        let model = |chat| db.chats().unwrap().into_iter().find(|c| c.chat == chat).unwrap().model;
        db.follow_renamed(&["a-q"]).unwrap();
        assert_eq!(model(mine), "a-q", "still listed, so nothing moves");
        found("q", "/a.gguf", 2); // the other "q" was deleted; a helper came too, so the size grew
        db.follow_renamed(&["a-q", "q"]).unwrap();
        assert_eq!(model(mine), "a-q", "a name still listed is left alone");
        db.follow_renamed(&["q"]).unwrap();
        assert_eq!((model(mine).as_str(), model(other).as_str()), ("q", "b-q"), "one whose file isn't here stays");
        assert_eq!(db.setting("default_model").unwrap(), "q");
        let said: Vec<_> = db.messages(mine, None).unwrap().0.into_iter().filter_map(|m| m.model).collect();
        assert_eq!(said, ["q"], "or the next reply would say the model was switched");
        let saved: serde_json::Value = serde_json::from_str(&db.model("q").unwrap().unwrap().4).unwrap();
        assert_eq!((db.load_ms("q").unwrap(), db.memory_of("q").unwrap()), (Some(20_000), Some(16)));
        assert_eq!(
            (&saved["speed"], &saved["measured_at"], &saved["helped"]),
            (&31.4.into(), &32768.into(), &false.into())
        );
        db.measured("q", &crate::engine::Measured { load_ms: 9, ..m }, 32768, true).unwrap();
        db.follow_renamed(&["q"]).unwrap();
        assert_eq!(db.load_ms("q").unwrap(), Some(9), "its own measures stay");
        found("ollama", "ollama", 1);
        db.follow_renamed(&["q"]).unwrap(); // an Ollama tag isn't a file: Ollama may only be off
    }

    #[test]
    fn a_score_decides_trust_and_a_family_no_longer_does() {
        let (_t, db) = fresh();
        let settings =
            |k: &str| -> serde_json::Value { serde_json::from_str(&db.model(k).unwrap().unwrap().4).unwrap() };
        let (safe, trusted) = (r#"{"context":8192,"tools":false}"#, r#"{"context":32768,"tools":true}"#);
        db.found("q", "llama", "/q.gguf", 1, "{}", safe).unwrap();
        assert!(db.checked("q", 2, 3).unwrap());
        let s = settings("q");
        assert_eq!(
            (&s["context"], &s["tools"], &s["checked"]),
            (&32768.into(), &true.into(), &serde_json::json!({"passed": 2, "of": 3}))
        );
        db.found("q", "llama", "/q.gguf", 1, "{}", safe).unwrap();
        assert_eq!(settings("q")["tools"], true, "a family's lower trust doesn't undo a score");
        assert!(db.checked("q", 1, 3).unwrap());
        assert_eq!((settings("q")["context"].clone(), settings("q")["tools"].clone()), (8192.into(), false.into()));
        db.found("q", "llama", "/q.gguf", 1, "{}", trusted).unwrap();
        assert_eq!(settings("q")["tools"], false, "nor does a family's higher trust");
        assert!(!db.checked("none", 3, 3).unwrap(), "an unsaved model");
    }

    #[test]
    fn a_safe_record_takes_a_trusted_one_and_keeps_what_was_measured() {
        let (_t, db) = fresh();
        let settings =
            |k: &str| -> serde_json::Value { serde_json::from_str(&db.model(k).unwrap().unwrap().4).unwrap() };
        let (safe, trusted) = (r#"{"context":8192,"tools":false}"#, r#"{"context":32768,"tools":true}"#);
        db.found("q", "llama", "/q.gguf", 1, "{}", safe).unwrap();
        let m = crate::engine::Measured { load_ms: 1, memory: 1, speed: 32.5, low_memory: false, note: None };
        db.measured("q", &m, 8192, false).unwrap();
        db.found("q", "llama", "/q.gguf", 1, "{}", safe).unwrap();
        assert_eq!(settings("q")["context"], 8192, "a safe record stays safe while the model is unknown");
        db.found("q", "llama", "/q.gguf", 1, "{}", trusted).unwrap();
        assert_eq!(
            settings("q"),
            serde_json::json!({"context": 32768, "tools": true, "speed": 32.5, "measured_at": 8192, "helped": false})
        );
        db.found("t", "llama", "/t.gguf", 1, "{}", r#"{"context":16384,"tools":true}"#).unwrap();
        db.found("t", "llama", "/t.gguf", 1, "{}", trusted).unwrap();
        assert_eq!(settings("t")["context"], 16384, "a trusted record is kept as it is");
        db.found("q", "llama", "/q.gguf", 1, "{}", safe).unwrap();
        assert_eq!(
            settings("q"),
            serde_json::json!({"context": 8192, "tools": false, "speed": 32.5, "measured_at": 8192, "helped": false}),
            "no longer trusted"
        );
    }

    #[test]
    fn opens_with_the_promised_settings_and_eight_tables() {
        let (_t, db) = fresh();
        let q = |p: &str| db.conn.query_row(&format!("PRAGMA {p}"), [], |r| r.get::<_, i64>(0)).unwrap();
        assert_eq!((q("synchronous"), q("foreign_keys"), q("secure_delete"), q("cache_size")), (2, 1, 1, -2000));
        let mode: String = db.conn.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
        let tables: i64 =
            db.conn.query_row("SELECT count(*) FROM sqlite_master WHERE type = 'table'", [], |r| r.get(0)).unwrap();
        assert_eq!(tables, 8);
        assert_eq!(q("user_version"), STEPS.len() as i64);
    }

    #[test]
    fn chats_messages_and_their_order() {
        let (_t, db) = fresh();
        let (a, m1) = db.create_chat("\n  Why is my loop slow?\nIt counts to a billion.", None, None).unwrap();
        let (b, _) = db.create_chat("Hi", Some("qwen3.6:27b"), Some(Effort::On)).unwrap();
        let m2 = db.send(a, "Still slow").unwrap();
        assert!(m2 > m1);
        let list = db.chats().unwrap();
        assert_eq!(list.iter().map(|c| c.chat).collect::<Vec<_>>(), vec![a, b], "the chat sent to last comes first");
        assert_eq!(
            (list[0].title.as_str(), list[0].model.as_str(), list[0].effort),
            ("Why is my loop slow?", "inkling-2-mini", Some(Effort::Low))
        );
        assert_eq!((list[1].effort, list[1].state), (Some(Effort::On), State::Queued));
        let (msgs, more) = db.messages(a, None).unwrap();
        assert_eq!((msgs.iter().map(|m| m.message).collect::<Vec<_>>(), more), (vec![m2, m1], false));
        assert!(db.send(999, "x").is_err());
    }

    #[test]
    fn replies_carry_their_thinking_and_pages_hold_50() {
        let (_t, db) = fresh();
        let (chat, _) = db.create_chat("q0", None, None).unwrap();
        let add = |role: &str, text: &str| {
            db.conn
                .execute("INSERT INTO messages (chat, role, text, state, model, created) VALUES (?1, ?2, ?3, 'done', 'inkling-2-mini', 1)", params![chat, role, text])
                .unwrap();
            db.conn.last_insert_rowid() as Id
        };
        add("thinking", "think 0");
        let r0 = add("agent", "answer 0");
        for i in 1..60 {
            add("you", &format!("q{i}"));
            add("agent", &format!("a{i}"));
        }
        let (page, more) = db.messages(chat, None).unwrap();
        assert_eq!((page.len(), more), (50, true));
        assert_eq!(page[0].thinking, None);
        let (second, more) = db.messages(chat, Some(page[49].message)).unwrap();
        assert_eq!((second.len(), more), (50, true));
        let (third, more) = db.messages(chat, Some(second[49].message)).unwrap();
        assert_eq!((third.len(), more), (20, false), "120 in all: 60 questions and 60 replies");
        let first = third.iter().find(|m| m.message == r0).unwrap();
        assert_eq!((first.thinking.as_deref(), first.role), (Some("think 0"), Role::Assistant));
        assert!(third.iter().filter(|m| m.message != r0).all(|m| m.thinking.is_none()));
    }

    #[test]
    fn deleting_a_chat_leaves_none_of_its_text() {
        let (t, db) = fresh();
        let (chat, _) = db.create_chat("the secret word is pelican", None, None).unwrap();
        db.create_chat("another chat", None, None).unwrap();
        for f in ["outputs", "undo"] {
            std::fs::create_dir_all(t.0.join(f).join(chat.to_string())).unwrap();
            std::fs::write(t.0.join(f).join(chat.to_string()).join("x"), "pelican").unwrap();
        }
        std::fs::write(t.0.join(BACKUP), "pelican").unwrap();
        db.delete_chat(chat).unwrap();
        assert!(db.messages(chat, None).is_err());
        assert!(!t.0.join("outputs").join(chat.to_string()).exists() && !t.0.join(BACKUP).exists());
        for entry in walk(&t.0) {
            let bytes = std::fs::read(&entry).unwrap();
            assert!(!bytes.windows(7).any(|w| w == b"pelican"), "found in {}", entry.display());
        }
        assert_eq!(db.log_page(None).unwrap().0[0].text, format!("chat {chat} deleted"));
    }

    fn walk(dir: &Path) -> Vec<PathBuf> {
        let mut out = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() { out.extend(walk(&e.path())) } else { out.push(e.path()) }
        }
        out
    }

    #[test]
    fn settings_have_defaults_and_refuse_bad_values() {
        let (_t, db) = fresh();
        assert_eq!(db.setting("default_effort").unwrap(), "low");
        db.set_setting("default_effort", "high").unwrap();
        assert_eq!(db.create_chat("x", None, None).map(|_| db.chats().unwrap()[0].effort).unwrap(), Some(Effort::High));
        assert!(db.set_setting("default_effort", "max").is_err());
        assert!(db.set_setting("default_model", " ").is_err());
        assert!(db.set_setting("run_without_asking", "yes").is_err());
        assert_eq!(db.settings().unwrap().len(), SETTINGS.len());
    }

    #[test]
    fn new_chats_use_the_picked_model_until_you_choose_a_default() {
        let (_t, db) = fresh();
        assert_eq!(db.default_model().unwrap(), "inkling-2-mini", "before a look at this Mac's models");
        db.set_default_pick("here").unwrap();
        db.create_chat("x", None, None).unwrap();
        assert_eq!((db.chats().unwrap()[0].model.as_str(), &*db.default_model().unwrap()), ("here", "here"));
        assert_eq!(db.setting("default_model").unwrap(), "inkling-2-mini", "your default isn't changed");
        db.set_setting("default_effort", "high").unwrap();
        assert_eq!(db.default_model().unwrap(), "here", "another setting leaves it");
        db.set_setting("default_model", "mine").unwrap();
        assert_eq!(db.default_model().unwrap(), "mine", "your choice counts at once");
        assert!(db.set_setting("default_pick", "x").is_err(), "only a look at the models sets it");
    }

    #[test]
    fn stop_and_set() {
        let (_t, db) = fresh();
        let (chat, m) = db.create_chat("x", None, None).unwrap();
        assert_eq!(db.stop(Some(m)).unwrap(), 1);
        assert_eq!(db.stop(Some(m)).unwrap(), 0, "already stopped");
        db.send(chat, "y").unwrap();
        db.send(chat, "z").unwrap();
        assert_eq!(db.stop(None).unwrap(), 2);
        db.set_chat(chat, Some(" Renamed "), None, Some(Effort::Medium)).unwrap();
        let c = &db.chats().unwrap()[0];
        assert_eq!((c.title.as_str(), c.model.as_str(), c.effort), ("Renamed", "inkling-2-mini", Some(Effort::Medium)));
        assert!(db.set_chat(chat, Some(""), None, None).is_err());
    }

    #[test]
    fn export_is_markdown_in_order() {
        let (_t, db) = fresh();
        let (chat, _) = db.create_chat("Hi", None, None).unwrap();
        db.conn.execute("INSERT INTO messages (chat, role, text, model, created) VALUES (?1, 'agent', 'Hello', 'inkling-2-mini', 1)", [chat]).unwrap();
        assert_eq!(db.export(chat).unwrap(), "# Hi\n\n**You**\n\nHi\n\n**inkling-2-mini**\n\nHello\n");
    }

    #[test]
    fn a_saved_step_comes_back_with_its_tool_and_how_it_ended() {
        let (_t, db) = fresh();
        let (chat, _) = db.create_chat("Fix", None, None).unwrap();
        let call =
            |name: &str, result: &str| serde_json::json!({"name": name, "args": "{}", "result": result}).to_string();
        let edit = db.save_tool(chat, None, "Edit a.py", &call("edit_file", "ok")).unwrap();
        db.step_ended(edit, StepState::Denied, None).unwrap();
        db.save_tool(chat, None, "Run make", &call("run_command", "The command ended with exit code 2.\nx")).unwrap();
        db.save_tool(chat, None, "Run ls", &call("run_command", "The command ended with exit code 0.\nx")).unwrap();
        db.save_tool(chat, None, "Read b", &call("read_file", "Refused: outside the project")).unwrap();
        let (shown, _) = db.messages(chat, None).unwrap();
        let steps: Vec<_> =
            shown.iter().rev().filter_map(|m| m.step.clone().map(|s| Some((s.tool, s.state)))).collect();
        assert_eq!(
            steps,
            [
                Some(("edit_file".into(), StepState::Denied)),
                Some(("run_command".into(), StepState::Failed)),
                Some(("run_command".into(), StepState::Done)),
                Some(("read_file".into(), StepState::Failed)),
            ],
            "saved state first; for older rows a non-zero exit or a refusal is a failure"
        );
    }

    #[test]
    fn export_has_commands_and_diffs_but_not_what_was_read() {
        let (_t, db) = fresh();
        let (chat, _) = db.create_chat("Fix", None, None).unwrap();
        let call = |name: &str, args: serde_json::Value, result: &str| {
            serde_json::json!({"name": name, "args": args.to_string(), "result": result}).to_string()
        };
        let read = call("read_file", serde_json::json!({"path": "a.py"}), "SECRET_FILE_TEXT");
        db.save_tool(chat, None, "Read a.py", &read).unwrap();
        let ran = call(
            "run_command",
            serde_json::json!({"command": "make test\necho ```"}),
            "The command ended with exit code 2.\nOUTPUT_TEXT",
        );
        db.save_tool(chat, None, "Run make test", &ran).unwrap();
        let edit = call("edit_file", serde_json::json!({"path": "a.py", "old": "x = 1\ny = 2", "new": "x = 3"}), "ok");
        db.save_tool(chat, None, "Edit a.py", &edit).unwrap();
        db.save_tool(
            chat,
            None,
            "Create b.py",
            &call("create_file", serde_json::json!({"path": "b.py", "text": "z"}), "ok"),
        )
        .unwrap();
        db.conn
            .execute("INSERT INTO messages (chat, role, text, created) VALUES (?1, 'thinking', 'THOUGHT', 1)", [chat])
            .unwrap();
        db.conn
            .execute("INSERT INTO messages (chat, role, text, created) VALUES (?1, 'check', 'Tests passed', 1)", [chat])
            .unwrap();
        let md = db.export(chat).unwrap();
        assert!(md.contains("*Read a.py*"), "{md}");
        assert!(md.contains("````sh\nmake test\necho ```\n````\nThe command ended with exit code 2.\n"), "{md}");
        assert!(md.contains("`a.py`\n```diff\n-x = 1\n-y = 2\n+x = 3\n```"), "{md}");
        assert!(md.contains("`b.py`, new\n```diff\n+z\n```"), "{md}");
        assert!(md.contains("*Tests passed*"), "{md}");
        for hidden in ["SECRET_FILE_TEXT", "OUTPUT_TEXT", "THOUGHT"] {
            assert!(!md.contains(hidden), "{hidden} in {md}");
        }
    }

    #[test]
    fn storage_counts_each_part_on_disk_and_not_through_links() {
        let (t, db) = fresh();
        std::fs::create_dir_all(t.0.join("undo/3")).unwrap();
        std::fs::write(t.0.join("undo/3/a"), vec![1u8; 100_000]).unwrap();
        std::fs::create_dir_all(t.0.join("engine/9e0a")).unwrap();
        std::fs::write(t.0.join("engine/9e0a/llama-server"), vec![1u8; 50_000]).unwrap();
        std::fs::create_dir_all(t.0.join("work")).unwrap();
        std::fs::write(t.0.join("big"), vec![1u8; 1_000_000]).unwrap();
        std::os::unix::fs::symlink(t.0.join("big"), t.0.join("work/link")).unwrap();
        let got: BTreeMap<String, u64> = db.storage().into_iter().map(|s| (s.part, s.bytes)).collect();
        assert_eq!(got.len(), 7);
        assert!(got["The model engine's copy"] >= 50_000, "{got:?}");
        assert!(got["Undo copies"] >= 100_000 && got["Undo copies"] < 200_000, "{got:?}");
        assert!(got["Chats, settings and log"] > 0);
        assert!(got["Commands' scratch space"] < 100_000, "a link isn't followed: {got:?}");
        assert_eq!((got["Command output"], got["Upgrade backup"]), (0, 0));
    }

    #[test]
    fn log_pages_never_split_a_second_so_none_is_skipped() {
        let (_t, db) = fresh();
        db.conn.execute("DELETE FROM log", []).unwrap();
        for (time, n) in [(10u64, 60), (20, 60), (30, 50)] {
            for i in 0..n {
                db.conn.execute("INSERT INTO log VALUES (?1, 'k', ?2)", params![time, format!("{time}-{i}")]).unwrap();
            }
        }
        let (mut all, mut before, mut pages) = (Vec::new(), None, 0);
        loop {
            let (entries, more) = db.log_page(before).unwrap();
            pages += 1;
            before = entries.last().map(|e| e.time);
            all.extend(entries);
            if !more {
                break;
            }
        }
        assert_eq!(all.len(), 170, "every line, once");
        assert_eq!(all.iter().map(|e| &e.text).collect::<BTreeSet<_>>().len(), 170);
        assert_eq!(pages, 2, "the 100th line is at 20 s: all 110 at 30 and 20 s, then the 60 at 10 s");
        assert_eq!(db.log_page(Some(10)).unwrap(), (vec![], false));
    }

    #[test]
    fn clearing_the_log_leaves_one_line_saying_so() {
        let (_t, db) = fresh();
        db.log("chat", "chat 1 deleted").unwrap();
        db.clear_log().unwrap();
        let (entries, more) = db.log_page(None).unwrap();
        assert_eq!(
            (entries.iter().map(|e| e.text.as_str()).collect::<Vec<_>>(), more),
            (vec!["activity log cleared"], false)
        );
    }

    #[test]
    fn after_a_crash_nothing_restarts_by_itself() {
        let t = Tmp::new();
        {
            let (db, _) = Db::open(&t.0).unwrap();
            let (chat, m) = db.create_chat("x", None, None).unwrap();
            db.conn.execute("UPDATE messages SET state = 'working' WHERE id = ?1", [m]).unwrap();
            let done = db.send(chat, "y").unwrap();
            db.conn.execute("UPDATE messages SET state = 'done' WHERE id = ?1", [done]).unwrap();
            for state in ["waiting", "starting", "done"] {
                db.conn
                    .execute("INSERT INTO actions (message, kind, state) VALUES (?1, 'edit', ?2)", params![m, state])
                    .unwrap();
            }
        } // dropped without any tidying, as a crash would
        let (db, opened) = Db::open(&t.0).unwrap();
        assert_eq!(opened.interrupted, 1);
        let states: Vec<String> = db
            .conn
            .prepare("SELECT state FROM actions ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|s| s.unwrap())
            .collect();
        assert_eq!(states, ["denied", "starting", "done"], "starting is left for task::after_crash");
        let (msgs, _) = db.messages(1, None).unwrap();
        assert_eq!(msgs.iter().map(|m| m.state).collect::<Vec<_>>(), [State::Done, State::Interrupted]);
        assert_eq!(msgs[1].why.as_deref(), Some("Localsmith closed before it ended"));
        assert_eq!(db.log_page(None).unwrap().0[0].text, "1 unfinished tasks marked interrupted");
    }

    #[test]
    fn upgrading_to_check_rows_keeps_every_message_and_its_links() {
        let t = Tmp::new();
        let (db, _) = Db::open_with(&t.0, &STEPS[..2]).unwrap();
        let (chat, m) = db.create_chat("hi", Some("fake"), None).unwrap();
        db.add_copy(m, "a.txt", "edited", ("x", "y"), None).unwrap();
        assert!(db.save_check(chat, None, "c", "{}", true).is_err(), "no check rows before");
        drop(db);
        let (db, opened) = Db::open(&t.0).unwrap();
        assert_eq!(opened.upgraded_from, Some(2));
        assert!(db.has_copy(m, "a.txt").unwrap(), "the copy still points at its message");
        db.save_check(chat, None, "Localsmith check: true · ✓ Check passed", "{}", true).unwrap();
        assert_eq!(db.messages(chat, None).unwrap().0[0].role, Role::Check);
        db.delete_chat(chat).unwrap();
        let left: i64 = db.conn.query_row("SELECT COUNT(*) FROM copies", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0, "deleting still cascades");
    }

    #[test]
    fn an_upgrade_backs_up_first_and_a_failed_one_changes_nothing() {
        let t = Tmp::new();
        let (db, _) = Db::open(&t.0).unwrap();
        db.create_chat("keep me", None, None).unwrap();
        drop(db);
        let n = STEPS.len();
        let good = [STEPS, &["ALTER TABLE chats ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;"]].concat();
        let bad =
            [STEPS, &["ALTER TABLE chats ADD COLUMN x INTEGER;", "ALTER TABLE nowhere ADD COLUMN y INTEGER;"]].concat();
        let e = Db::open_with(&t.0, &bad).err().unwrap();
        assert!(e.contains(&format!("upgrade from version {n} failed")), "{e}");
        let (db, opened) = Db::open(&t.0).unwrap();
        assert_eq!((opened.upgraded_from, db.chats().unwrap()[0].title.as_str()), (None, "keep me"));
        let cols: i64 = db
            .conn
            .query_row("SELECT count(*) FROM pragma_table_info('chats') WHERE name = 'x'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(cols, 0, "the half-done upgrade was put back");
        drop(db);
        let (db, opened) = Db::open_with(&t.0, &good).unwrap();
        assert_eq!(opened.upgraded_from, Some(n as u32));
        assert!(t.0.join(BACKUP).exists());
        assert_eq!(db.chats().unwrap()[0].title, "keep me");
        drop(db);
        assert!(Db::open(&t.0).err().unwrap().contains("newer than this core"));
    }

    #[test]
    fn a_damaged_file_is_kept_and_a_new_one_starts() {
        let t = Tmp::new();
        std::fs::write(t.0.join(DB), b"this is not a database, it is a shopping list").unwrap();
        let (db, opened) = Db::open(&t.0).unwrap();
        let kept = opened.damaged.unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"this is not a database, it is a shopping list");
        assert!(db.chats().unwrap().is_empty());
        assert!(db.log_page(None).unwrap().0[0].text.starts_with("database damaged; kept as localsmith-damaged-"));
    }

    #[test]
    fn random_damage_never_crashes() {
        let mut rng = crate::proto::tests::Rng(0xdb_dead);
        for round in 0..40 {
            let t = Tmp::new();
            {
                let (db, _) = Db::open(&t.0).unwrap();
                for i in 0..30 {
                    db.create_chat(&format!("chat {i} {}", "words ".repeat(50)), None, None).unwrap();
                }
            }
            let path = t.0.join(DB);
            let _ = Connection::open(&path).unwrap().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
            let mut bytes = std::fs::read(&path).unwrap();
            let start = if round % 4 == 0 { 0 } else { 100 };
            for _ in 0..1 + rng.below(64) {
                let at = start + rng.below((bytes.len() - start) as u64) as usize;
                bytes[at] = rng.next() as u8;
            }
            std::fs::write(&path, &bytes).unwrap();
            if let Ok((db, _)) = Db::open(&t.0) {
                let _ = db.chats(); // may fail on damage quick_check missed, but must not crash
            }
        }
    }

    #[test]
    fn attack_b_the_env_switch_and_a_read_secret_stop_browsing_for_good() {
        let (_t, db) = fresh();
        db.conn.execute("INSERT INTO projects (id, name, path) VALUES (1, 'p', '/tmp/p')", []).unwrap();
        let (a, _) = db.create_chat("hi", None, None).unwrap();
        let (b, _) = db.create_chat("hi", None, None).unwrap();
        db.conn.execute("UPDATE chats SET project = 1, browser = 1 WHERE id IN (?1, ?2)", [a, b]).unwrap();
        assert!(!db.no_browsing(a).unwrap());
        db.set_env(1, true).unwrap();
        assert!(db.no_browsing(a).unwrap() && db.no_browsing(b).unwrap(), "every chat in the project");
        let browser: i64 = db.conn.query_row("SELECT browser FROM chats WHERE id = ?1", [a], |r| r.get(0)).unwrap();
        assert_eq!(browser, 0);
        db.set_env(1, false).unwrap();
        let (c, _) = db.create_chat("hi", None, None).unwrap();
        db.conn.execute("UPDATE chats SET project = 1 WHERE id = ?1", [c]).unwrap();
        assert!(db.no_browsing(c).unwrap(), "a new chat waits for the warning");
        db.confirm_env_off(1).unwrap();
        assert!(!db.no_browsing(c).unwrap(), "after the warning, new chats may browse");
        assert!(db.no_browsing(a).unwrap(), "turning it off doesn't restore existing chats");
        let (d, _) = db.create_chat("hi", None, None).unwrap();
        assert!(!db.no_browsing(d).unwrap());
        db.mark_secret_read(d).unwrap();
        assert!(db.no_browsing(d).unwrap(), "a chat that read a secret");
        assert!(db.no_browsing(9999).unwrap(), "an unknown chat");
    }

    #[test]
    fn attack_b_a_chat_made_while_the_env_switch_was_on_never_browses_after() {
        let (_t, db) = fresh();
        db.conn.execute("INSERT INTO projects (id, name, path) VALUES (1, 'p', '/tmp/p')", []).unwrap();
        db.set_env(1, true).unwrap();
        let (a, _) = db.create_chat("hi", None, None).unwrap();
        db.conn.execute("UPDATE chats SET project = 1 WHERE id = ?1", [a]).unwrap();
        db.set_env(1, false).unwrap();
        db.confirm_env_off(1).unwrap();
        assert!(db.no_browsing(a).unwrap(), "its commands could read .env");
    }

    pub fn browsing(db: &Db, chat: Id) -> bool {
        db.conn.query_row("SELECT browser FROM chats WHERE id = ?1", [chat], |r| r.get(0)).unwrap()
    }

    #[test]
    fn attack_h_a_site_approved_in_one_chat_isnt_in_another() {
        let (_t, db) = fresh();
        let (a, b) = (db.create_chat("a", None, None).unwrap().0, db.create_chat("b", None, None).unwrap().0);
        db.approve_site(a, "a.com", true).unwrap();
        db.approve_site(a, "a.com", false).unwrap();
        assert_eq!(db.sites(a).unwrap().get("a.com"), Some(&true), "reading it again doesn't take clicks back");
        assert!(db.sites(b).unwrap().is_empty());
        db.set_browsing(a, true).unwrap();
        assert!(!db.browsing(b).unwrap(), "nor is browsing on there");
    }

    #[test]
    fn attack_h_browsing_never_turns_on_past_a_secret() {
        let (_t, db) = fresh();
        db.conn.execute("INSERT INTO projects (id, name, path) VALUES (1, 'p', '/tmp/p')", []).unwrap();
        let chat = || db.create_chat("hi", None, None).unwrap().0;
        let (a, b, c) = (chat(), chat(), chat());
        db.stop(None).unwrap(); // only a chat with no task running can move
        for x in [a, b] {
            db.set_browsing(x, true).unwrap();
            assert!(browsing(&db, x));
        }
        db.set_browsing(b, false).unwrap();
        assert!(!browsing(&db, b));
        db.mark_secret_read(b).unwrap();
        assert_eq!(db.set_browsing(b, true).unwrap_err(), NO_BROWSING, "it read a secret");
        db.set_env(1, true).unwrap();
        db.move_chat(a, 1).unwrap();
        assert!(!browsing(&db, a), "moving into a project whose commands read .env stops it");
        assert!(db.set_browsing(a, true).is_err(), "and it can't come back on there");
        db.set_env(1, false).unwrap();
        assert!(db.set_browsing(a, true).is_err(), "nor before you confirm copies may remain");
        db.confirm_env_off(1).unwrap();
        db.set_browsing(c, true).unwrap();
        db.move_chat(c, 1).unwrap();
        assert!(browsing(&db, c), "a project with nothing to hide leaves it on");
        assert!(db.set_browsing(999, true).is_err());
    }

    #[test]
    fn neos_port_is_checked_and_its_accepted_tools_arent_a_setting() {
        let (_t, db) = fresh();
        assert_eq!(db.setting("neo_port").unwrap(), "9010");
        for bad in ["80", "0", "65536", "-1", "example.com", "127.0.0.1:9010", ""] {
            assert!(db.set_setting("neo_port", bad).is_err(), "{bad}");
        }
        db.set_setting("neo_port", "9200").unwrap();
        assert!(db.set_setting("neo_accepted", "abc").is_err());
        assert_eq!(db.setting("neo_accepted").unwrap(), "");
    }

    #[test]
    fn one_undo_copy_per_file_per_message() {
        let (_t, db) = fresh();
        let (_, m) = db.create_chat("hi", None, None).unwrap();
        assert!(!db.has_copy(m, "a.txt").unwrap());
        db.add_copy(m, "a.txt", "edited", ("b0", "a0"), Some("x1")).unwrap();
        db.add_copy(m, "new.txt", "created", ("", "a1"), None).unwrap();
        assert!(db.has_copy(m, "a.txt").unwrap());
        assert!(db.has_copy(m, "new.txt").unwrap(), "made by the agent: nothing was there before, so no copy");
        let expires: u64 = db.conn.query_row("SELECT expires FROM copies LIMIT 1", [], |r| r.get(0)).unwrap();
        assert!(expires >= now() + DAY - 5);
    }

    impl Db {
        /// Puts a chat in a project at `path`, as adding it will (Stage 2.6).
        pub fn link_project(&self, chat: Id, path: &Path) -> Id {
            let id = crate::paths::saved_id(path).unwrap();
            let sql = "INSERT INTO projects (name, path, file_id) VALUES ('p', ?1, ?2)";
            self.conn.execute(sql, params![path.to_str().unwrap(), id]).unwrap();
            let project = self.conn.last_insert_rowid() as Id;
            self.conn.execute("UPDATE chats SET project = ?1 WHERE id = ?2", params![project, chat]).unwrap();
            project
        }

        /// The oldest queued task; the worker asks `queue.rs`, which knows more.
        pub fn next_task(&self) -> Result<Option<Task>> {
            Ok(self.tasks(None)?.into_iter().next().map(|t| t.0))
        }

        pub fn conn(&self) -> &Connection {
            &self.conn
        }

        pub fn last_action_state(&self) -> Result<String> {
            self.conn.query_row("SELECT state FROM actions ORDER BY id DESC LIMIT 1", [], |r| r.get(0)).map_err(err)
        }
    }

    #[test]
    fn attack_e_a_crash_or_closing_denies_every_waiting_approval() {
        let t = Tmp::new();
        let (first, second) = {
            let (db, _) = Db::open(&t.0).unwrap();
            let (_, m) = db.create_chat("x", None, None).unwrap();
            let a = db.wait_action(m, None, "command", "make test", "fp").unwrap();
            let b = db.wait_action(m, None, "edit", "src/a.rs", "fp2").unwrap();
            assert!(db.end_wait(b, true).unwrap());
            assert!(!db.end_wait(b, false).unwrap(), "an approval ends once");
            (a, b)
        };
        let (db, _) = Db::open(&t.0).unwrap();
        let state =
            |id: Id| db.conn.query_row("SELECT state FROM actions WHERE id = ?1", [id], |r| r.get::<_, String>(0));
        assert_eq!(state(first).unwrap(), "denied");
        assert_eq!(state(second).unwrap(), "allowed", "allowed, and what then happened has its own row");
        assert!(!db.end_wait(first, true).unwrap(), "a denied approval can't be allowed later");
    }

    #[test]
    fn attack_f_new_chats_start_in_manual_and_modes_are_per_chat() {
        let (_t, db) = fresh();
        let (a, _) = db.create_chat("a", None, None).unwrap();
        let (b, _) = db.create_chat("b", None, None).unwrap();
        assert_eq!(db.mode(a).unwrap(), Mode::Manual);
        for mode in Mode::ALL {
            db.set_mode(a, mode).unwrap();
            assert_eq!(db.mode(a).unwrap(), mode);
            assert_eq!(db.mode(b).unwrap(), Mode::Manual, "Accept edits lasts for that chat only");
        }
        assert!(db.set_mode(99, Mode::Plan).is_err() && db.mode(99).is_err());
    }

    #[test]
    fn removing_a_project_moves_its_chats_to_recents_but_not_while_a_task_runs() {
        let (_t, db) = fresh();
        let (chat, message) = db.create_chat("hi", Some("m"), None).unwrap();
        let project = db.link_project(chat, Path::new("/tmp"));
        assert_eq!(db.chats().unwrap()[0].project, Some(project));
        let e = db.remove_project(project).unwrap_err();
        assert!(e.contains("stop it first"), "{e}");
        db.set_state(message, State::Done, None).unwrap();
        db.set_rules(project, &[]).unwrap();
        assert_eq!(db.remove_project(project).unwrap(), 1);
        assert!(db.projects().unwrap().is_empty());
        assert_eq!(db.chats().unwrap()[0].project, None, "the chat is in Recents, with its messages");
        assert_eq!(db.messages(chat, None).unwrap().0.len(), 1);
        assert!(db.remove_project(project).is_err(), "already gone");
    }

    #[test]
    fn a_new_chat_starts_in_the_mode_you_chose_else_manual_and_its_summary_says_which() {
        let (_t, db) = fresh();
        let p = db.add_project("p", "/tmp/p", "1:2", None).unwrap();
        let (a, _) = db.create_chat_in(Some(p), "a", (Some("m"), None, Some(Mode::Plan))).unwrap();
        let (b, _) = db.create_chat_in(Some(p), "b", (Some("m"), None, None)).unwrap();
        assert_eq!((db.mode(a).unwrap(), db.mode(b).unwrap()), (Mode::Plan, Mode::Manual));
        db.set_mode(b, Mode::AcceptEdits).unwrap();
        let mode = |c: Id| db.chats().unwrap().into_iter().find(|s| s.chat == c).unwrap().mode;
        assert_eq!((mode(a), mode(b)), (crate::proto::ChatMode::Plan, crate::proto::ChatMode::AcceptEdits));
    }

    #[test]
    fn only_a_recents_chat_with_no_task_running_moves_into_a_project() {
        let (_t, db) = fresh();
        let (a, first) = db.create_chat("a", Some("m"), None).unwrap();
        let p = db.add_project("p", "/tmp/p", "1:2", None).unwrap();
        assert!(db.move_chat(a, p).is_err(), "its task is queued");
        db.set_state(first, State::Done, None).unwrap();
        assert!(db.move_chat(a, 99).is_err(), "no such project");
        db.move_chat(a, p).unwrap();
        let q = db.add_project("q", "/tmp/q", "1:3", None).unwrap();
        assert!(db.move_chat(a, q).is_err(), "already in a project");
        let (b, _) = db.create_chat_in(Some(q), "b", (Some("m"), None, None)).unwrap();
        assert_eq!(db.chats().unwrap().iter().find(|c| c.chat == b).unwrap().project, Some(q));
        assert!(db.create_chat_in(Some(99), "c", (Some("m"), None, None)).is_err());
    }

    #[test]
    fn always_allow_rules_are_kept_per_project_and_drop_after_30_days() {
        let (_t, db) = fresh();
        db.conn.execute("INSERT INTO projects (id, name, path) VALUES (1, 'p', '/a'), (2, 'q', '/b')", []).unwrap();
        assert!(db.rules(1).unwrap().is_empty());
        let rule = |c: &str, used| Rule { command: c.into(), sandbox: "s".into(), used };
        db.set_rules(1, &[rule("make test", now()), rule("make lint", now() - RULE_SECS - 1)]).unwrap();
        assert_eq!(db.rules(1).unwrap(), vec![rule("make test", now())]);
        assert!(db.rules(2).unwrap().is_empty(), "one project's rules aren't another's");
    }
}

//! Mission Control (F19; ARCHITECTURE section 11, Backend 1 section 10): the facts the opening
//! page shows. Gathering reads the database, read-only git and the project's notes files only: it
//! never loads a model, never asks the Guard for anything, and never changes a project.

use crate::db::{self, Activity, Db, ProjectRow};
use crate::install::{date, iso as day};
use crate::paths::Project;
use crate::project::{self, Git};
use crate::prompt;
use crate::proto::{
    Attention, CheckEnd, Evidence, Id, MissionNotes, MissionProject, MissionTask, NextStep, NoteItem, NoteSource,
    ProjectTests, Reply, TaskItem, TestsEnd,
};
use crate::run;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// One refresh at a time: opening the page again while one runs doesn't start another.
static REFRESHING: AtomicBool = AtomicBool::new(false);

/// The page at once: the core's tasks as they are now, git's and the notes' facts as last read,
/// and the order of importance they make.
pub fn get(db: &Db) -> Result<Reply, String> {
    let [needs, running, failed, done] = db.mission_tasks()?;
    let (activity, now) = (db.project_activity()?, db::now());
    let (saved, tests) = (db.mission_git()?, db.project_tests()?);
    let mut projects: Vec<MissionProject> = db
        .projects()?
        .into_iter()
        .map(|row| match saved.get(&row.id).and_then(|f| serde_json::from_str::<MissionProject>(f).ok()) {
            Some(p) => MissionProject { name: row.name, ..p },
            None => unread(&row),
        })
        .collect();
    for p in &mut projects {
        let t = tests.get(&p.id).and_then(|t| serde_json::from_str(t).ok());
        decorate(p, activity.get(&p.id).cloned().unwrap_or_default(), t, now);
    }
    let hidden = hidden(db, now)?;
    let done = done.into_iter().filter(|d| !hidden.contains_key(&format!("done:{}", d.message)));
    // A chat that changed and ran nothing is finished work only until you've seen the answer.
    let unseen = db.unseen_chats()?;
    let done: Vec<MissionTask> = done.filter(|d| d.did.is_some() || unseen.contains(&d.chat)).collect();
    let tasks = Tasks { needs: &needs, running: &running, failed: &failed, done: &done };
    let (order, heading) = sort(&tasks, &projects, &unseen, &activity, &hidden, now);
    Ok(Reply::Mission { needs, running, failed, done, projects, order, heading })
}

/// What a finished task did, from its saved evidence: "2 files · check passed", never the model's
/// words. None if it changed and ran nothing.
pub fn did(evidence: &str) -> Option<String> {
    let e: Evidence = serde_json::from_str(evidence).ok()?;
    let count = |n: usize, what: &str| (n > 0).then(|| format!("{n} {what}{}", if n == 1 { "" } else { "s" }));
    let tests = e.tests.filter(|t| !t.stale).and_then(|t| match t.end {
        TestsEnd::Passed if t.after.is_empty() => Some("tests passed".to_string()),
        TestsEnd::Failed => Some("tests didn't pass".into()),
        _ => None,
    });
    let check = e.check.map(|c| match c.end {
        _ if c.stale => "check out of date".to_string(),
        CheckEnd::NotRun => "check couldn't run".into(),
        end => format!("check {}", format!("{end:?}").to_lowercase()),
    });
    let check = check.or(tests);
    let work = count(e.files.len(), "file").or_else(|| count(e.commands.len(), "command"));
    let parts: Vec<String> = [work, check].into_iter().flatten().collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The order and heading as things stand now, sent with each `mission` event.
fn order_now(db: &Db) -> Result<(Vec<Attention>, String), String> {
    let Reply::Mission { order, heading, .. } = get(db)? else { unreachable!() };
    Ok((order, heading))
}

fn unread(row: &ProjectRow) -> MissionProject {
    MissionProject { id: row.id, name: row.name.clone(), git: "unread".into(), ..MissionProject::default() }
}

/// A project goes quiet after 14 days with no task, commit, notes change or Run tests (D17).
const QUIET: u64 = 14 * 24 * 3600;

/// What `get` adds to the saved facts: the last Run tests, the one warning, quiet, and the next step.
fn decorate(p: &mut MissionProject, a: Activity, tests: Option<ProjectTests>, now: u64) {
    // Failed tests: the newest check, in a chat or by Run tests, failed and still current.
    let run = tests.as_ref().map(|t| (t.at, t.result.end == CheckEnd::Failed && !t.result.stale));
    let newest = [a.check, run].into_iter().flatten().max_by_key(|c| c.0);
    p.warning = warning(p, newest.is_some_and(|c| c.1));
    let notes = p.notes.iter().flat_map(|n| &n.files).map(|f| f.changed);
    let last =
        [a.updated, p.committed.unwrap_or(0), run.map_or(0, |r| r.0)].into_iter().chain(notes).max().unwrap_or(0);
    p.quiet = (last > 0 && last + QUIET <= now).then_some(true);
    p.tests = tests;
    p.next = next(p.notes.as_ref().and_then(|n| n.next.as_ref()), &a);
}

/// The next step (Backend 1 section 10): the latest chat's first unfinished task, then your
/// notes' first open item, then the model's "Next:" line. Only shown: it changes no other fact.
fn next(note: Option<&NoteItem>, a: &Activity) -> Option<NextStep> {
    let step = |text: &str, from: &str, source| NextStep { text: project::plain(text), from: from.into(), source };
    let tasks: Vec<TaskItem> = serde_json::from_str(&a.tasks).unwrap_or_default();
    let task = tasks.iter().find(|t| !t.done).map(|t| step(&t.text, "tasks", format!("model's Tasks in {}", a.title)));
    let note = || note.map(|n| step(&n.text, "notes", format!("{}, line {}", n.file, n.line)));
    let line = || prompt::next_line(&a.reply).map(|t| step(t, "model", format!("model's note in {}", a.title)));
    task.or_else(note).or_else(line)
}

/// What you hid that's still hidden: key to until.
fn hidden(db: &Db, now: u64) -> Result<BTreeMap<String, u64>, String> {
    let all: BTreeMap<String, u64> = serde_json::from_str(&db.hidden()?).unwrap_or_default();
    Ok(all.into_iter().filter(|(_, until)| *until > now).collect())
}

/// Hides one thing (UI section 5): a notes item until `until` (at most two days on) or until
/// its text changes, which gives it a new key; a finished task for good. Approvals can't be
/// hidden, and nothing else is hidden here: a queued task is removed with `task.stop`.
pub fn hide(db: &Db, key: &str, until: Option<u64>, now: u64) -> Result<(), String> {
    let until = match key.split(':').next() {
        Some("approval") => return Err("Approvals can't be hidden".into()),
        Some("notes") => {
            until.filter(|u| *u > now && *u <= now + 2 * 86_400).ok_or("A notes item hides until tomorrow")?
        }
        Some("done") if until.is_none() => now + 8 * 86_400, // the Done list shows 7 days
        _ => return Err("Only your notes' items and finished tasks can be hidden".into()),
    };
    let mut all = hidden(db, now)?;
    all.insert(key.into(), until);
    db.set_hidden(&serde_json::to_string(&all).map_err(|e| e.to_string())?)
}

/// Reads every project's git facts again, one after another, 3 seconds at most each, saving
/// each and handing it to `each` with the order and heading it makes. False if a refresh was
/// already running.
pub fn refresh(db: &Db, tools: &[PathBuf], each: Each) -> Result<bool, String> {
    if REFRESHING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    let done = refresh_all(db, tools, each);
    REFRESHING.store(false, Ordering::SeqCst);
    done.map(|_| true)
}

/// What a refresh hands on for each project: its facts, then the order and heading.
pub type Each<'a> = &'a mut dyn FnMut(MissionProject, (Vec<Attention>, String));

fn refresh_all(db: &Db, tools: &[PathBuf], each: Each) -> Result<(), String> {
    let saved = db.mission_git()?;
    for row in db.projects()? {
        let read = db::now();
        let last = saved.get(&row.id).and_then(|f| serde_json::from_str::<MissionProject>(f).ok());
        let tests = db.project_tests()?.get(&row.id).and_then(|t| serde_json::from_str::<ProjectTests>(t).ok());
        let mut p = match facts(&row, db.dir(), tools, tests.as_ref()) {
            Ok((g, notes, stale)) => {
                if let Some(mut t) = tests.clone().filter(|_| stale) {
                    t.result.stale = true; // files changed since Run tests: it no longer counts
                    db.set_project_tests(row.id, &serde_json::to_string(&t).map_err(|e| e.to_string())?)?;
                }
                let p = MissionProject { notes, ..of_git(&row, g, read) };
                // Work not committed or pushed: since the first refresh that saw it, while it lasts.
                let dirty = |p: &MissionProject| p.uncommitted.unwrap_or(0) + p.unpushed.unwrap_or(0) > 0;
                let since = last.as_ref().and_then(|l| l.dirty).unwrap_or(read);
                MissionProject { dirty: dirty(&p).then_some(since), ..p }
            }
            Err(why) => {
                // Couldn't refresh: the last known facts stay, with the reason and their time.
                let mut p = last.unwrap_or_else(|| unread(&row));
                p.why = Some(format!("Couldn't refresh: {why}"));
                if p.git == "unread" {
                    p.git = "failed".into();
                }
                p
            }
        };
        p.name = row.name.clone();
        let json = serde_json::to_string(&p).map_err(|e| e.to_string())?;
        db.set_mission_git(row.id, &json)?;
        let tests = db.project_tests()?.get(&row.id).and_then(|t| serde_json::from_str(t).ok());
        decorate(&mut p, db.project_activity()?.get(&row.id).cloned().unwrap_or_default(), tests, db::now());
        each(p, order_now(db)?);
    }
    Ok(())
}

/// Git's facts, the notes, and whether files changed since a Run tests that still counts.
type Facts = (Option<Git>, Option<MissionNotes>, bool);

fn facts(row: &ProjectRow, data: &Path, tools: &[PathBuf], tests: Option<&ProjectTests>) -> Result<Facts, String> {
    let p = Project::open_saved(&row.path, &row.file_id)?.named(row.secrets.clone());
    let home = data.join("homes").join(row.id.to_string());
    let setup = run::Setup {
        data,
        home,
        tools: tools.to_vec(),
        env_on: false,
        extra: row.secrets.clone(),
        limits: run::LIMITS,
    };
    let g = project::git_facts(&p, &setup)?;
    let committed = g.as_ref().and_then(|g| g.commit.as_ref()).and_then(|(t, _)| u64::try_from(*t).ok());
    let fresh = tests.filter(|t| !t.result.stale && !t.result.files.is_empty());
    let stale = fresh.is_some_and(|t| run::files_state(&p, p.names()).is_ok_and(|now| now != t.result.files));
    Ok((g, notes(&p, committed, db::now()), stale))
}

fn of_git(row: &ProjectRow, g: Option<Git>, read: u64) -> MissionProject {
    let Some(g) = g else {
        return MissionProject { git: "none".into(), read: Some(read), ..unread(row) };
    };
    let (committed, commit) = g.commit.map_or((None, None), |(t, s)| (u64::try_from(t).ok(), Some(s)));
    MissionProject {
        git: "yes".into(),
        branch: g.branch,
        commit,
        committed,
        uncommitted: Some(g.uncommitted),
        unpushed: g.unpushed,
        read: Some(read),
        ..unread(row)
    }
}

/// Uncommitted or unpushed work counts as left after this long with no task in the project.
const LEFT: u64 = 3 * 24 * 3600;

/// The core's task lists, as `Db::mission_tasks` gives them.
struct Tasks<'a> {
    needs: &'a [MissionTask],
    running: &'a [MissionTask],
    failed: &'a [MissionTask],
    done: &'a [MissionTask],
}

/// The order of importance (F19), fixed rules and no model: approvals, oldest first; failed or
/// interrupted tasks, newest first; notes waiting on you, by project; finished work you haven't
/// seen, newest first; work left uncommitted or unpushed for 3 days, longest first. Then the
/// heading: what needs you (ranks 1 to 3), else "Nothing needs you" while anything shows, runs
/// or a project has a warning, else "All clear".
fn sort(
    t: &Tasks,
    projects: &[MissionProject],
    unseen: &BTreeSet<Id>,
    activity: &BTreeMap<Id, Activity>,
    hidden: &BTreeMap<String, u64>,
    now: u64,
) -> (Vec<Attention>, String) {
    let mut out: Vec<Attention> = t.needs.iter().map(|m| task(1, "approval", m)).collect();
    out.extend(t.failed.iter().map(|m| task(2, "failed", m)));
    out.extend(projects.iter().flat_map(waiting_notes));
    out.extend(t.done.iter().filter(|m| unseen.contains(&m.chat)).map(|m| task(4, "unseen", m)));
    let mut left: Vec<&MissionProject> = projects
        .iter()
        .filter(|p| p.dirty.is_some_and(|d| d + LEFT <= now))
        .filter(|p| activity.get(&p.id).is_none_or(|a| a.updated + LEFT <= now))
        .collect();
    left.sort_by_key(|p| p.dirty);
    out.extend(left.into_iter().map(|p| Attention {
        project: Some(p.id),
        at: p.dirty,
        source: Some("git".into()),
        key: format!("left:{}", p.id),
        ..blank(5, "left", &changes(p))
    }));
    out.retain(|a| a.rank == 1 || !hidden.contains_key(&a.key)); // approvals are never hidden
    let needs = out.iter().filter(|a| a.rank <= 3).count();
    let warned = projects.iter().any(|p| p.warning.is_some());
    let heading = match needs {
        0 if out.is_empty() && t.running.is_empty() && !warned => "All clear".to_string(),
        0 => "Nothing needs you".to_string(),
        1 => "1 thing needs you".to_string(),
        n => format!("{n} things need you"),
    };
    (out, heading)
}

fn task(rank: u8, kind: &str, m: &MissionTask) -> Attention {
    let key = match rank {
        1 => format!("approval:{}", m.approval.unwrap_or_default()),
        2 => format!("failed:{}", m.message),
        _ => format!("done:{}", m.message),
    };
    Attention {
        key,
        project: m.project,
        chat: Some(m.chat),
        message: Some(m.message),
        approval: m.approval,
        at: Some(m.at),
        source: (rank == 2).then(|| m.state.clone()),
        ..blank(rank, kind, &m.title)
    }
}

/// A project's notes items waiting on you. The key holds the text's fingerprint, so a changed
/// item shows again even if hidden.
fn waiting_notes(p: &MissionProject) -> Vec<Attention> {
    let items = p.notes.iter().flat_map(|n| &n.waiting);
    items
        .map(|w| Attention {
            project: Some(p.id),
            source: Some(format!("{}, line {}", w.file, w.line)),
            date: w.date.clone(),
            key: format!("notes:{}:{}:{}", p.id, w.file, &crate::files::fingerprint(w.text.as_bytes())[..16]),
            ..blank(3, "notes", &w.text)
        })
        .collect()
}

fn blank(rank: u8, kind: &str, title: &str) -> Attention {
    Attention {
        key: String::new(),
        rank,
        kind: kind.into(),
        title: title.into(),
        project: None,
        chat: None,
        message: None,
        approval: None,
        at: None,
        source: None,
        date: None,
    }
}

/// "2 uncommitted, 1 unpushed": the work git shows, or empty.
fn changes(p: &MissionProject) -> String {
    let parts = [(p.uncommitted, "uncommitted"), (p.unpushed, "unpushed")];
    let shown: Vec<String> =
        parts.iter().filter_map(|(n, w)| n.filter(|n| *n > 0).map(|n| format!("{n} {w}"))).collect();
    shown.join(", ")
}

/// A project's one warning (UI section 5): failed tests before uncommitted or unpushed work.
fn warning(p: &MissionProject, failed_tests: bool) -> Option<String> {
    if failed_tests {
        return Some("Tests failed".into());
    }
    Some(changes(p)).filter(|c| !c.is_empty())
}

/// The notes files looked for, in this order. macOS ignores capitals, so `Docs/progress-tracker.md`
/// is found too.
const NOTE_FILES: [&str; 12] = [
    "PROGRESS.md",
    "TASKS.md",
    "TODO.md",
    "BOARD.md",
    "docs/PROGRESS.md",
    "docs/TASKS.md",
    "docs/TODO.md",
    "docs/BOARD.md",
    "Progress-tracker.md",
    "docs/Progress-tracker.md",
    "context/Progress-tracker.md",
    "docs/context/Progress-tracker.md",
];
/// The most read of each notes file; the rest is left out.
const NOTE_BYTES: u64 = 256 * 1024;
/// Items waiting on you, and conflicts, shown at most.
const SHOWN: usize = 5;
/// Notes this much older than the last commit are flagged as maybe out of date.
const STALE: u64 = 24 * 3600;
/// Words in an item, or its heading, that mark it as waiting on you. Lower case.
const YOU: [&str; 7] = ["waiting on you", "waiting on me", "needs you", "needs me", "you do:", "@you", "@me"];
/// Board headings: a plain list item under one of these is done, or open. Lower case.
const DONE_HEADS: [&str; 3] = ["done", "finished", "completed"];
const OPEN_HEADS: [&str; 11] = [
    "to do", "todo", "next", "next up", "next step", "next steps", "doing", "in progress", "waiting", "blocked",
    "backlog",
];

/// One list item found in a notes file.
struct Item {
    text: String,
    file: String,
    line: u32,
    done: bool,
    you: bool,
    date: Option<String>,
}

/// What the notes files say, read safely: a link out, a second name or a secret file isn't
/// read. `committed`: the last commit's time, to flag notes older than it. `None` if there are none.
fn notes(p: &Project, committed: Option<u64>, now: u64) -> Option<MissionNotes> {
    let (mut files, mut items, mut said) = (vec![], vec![], None);
    for name in NOTE_FILES {
        let Ok(o) = p.open_read(name) else { continue };
        if o.outside || o.class == crate::guard::Class::Secret {
            continue;
        }
        let mut bytes = vec![];
        if Read::take(&o.file, NOTE_BYTES).read_to_end(&mut bytes).is_err() {
            continue;
        }
        let changed = o.file.metadata().ok().and_then(|m| m.modified().ok());
        let changed = changed.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        let text = String::from_utf8_lossy(&bytes);
        items.extend(read_items(name, &text, now));
        said = said.or_else(|| said_next(name, &text, now));
        files.push(NoteSource { file: name.into(), changed });
    }
    if files.is_empty() {
        return None;
    }
    let conflicts = conflicts(&files, &items, committed);
    let shown = |i: &Item| NoteItem { text: i.text.clone(), file: i.file.clone(), line: i.line, date: i.date.clone() };
    let open: Vec<&Item> = items.iter().filter(|i| !i.done).collect();
    Some(MissionNotes {
        open: open.len() as u32,
        next: said.unwrap_or_else(|| open.first().map(|i| shown(i))),
        waiting: open.iter().filter(|i| i.you).take(SHOWN).map(|i| shown(i)).collect(),
        conflicts,
        files,
    })
}

/// The first filled-in "Next:" line in one file, which says the next step outright, so it comes
/// before any list item. `Some(None)`: it says nothing is left.
fn said_next(file: &str, text: &str, now: u64) -> Option<Option<NoteItem>> {
    let line = |(n, l)| prompt::next_text(l).filter(|t| !t.is_empty()).map(|t| (n, t));
    let (n, said) = text.lines().enumerate().find_map(line)?;
    let text = project::plain(said);
    let date = date(&text.to_lowercase(), now);
    Some((!prompt::nothing(said)).then(|| NoteItem { text, file: file.into(), line: n as u32 + 1, date }))
}

/// A list line's text: `- `, `* `, `+ `, `1. ` or `1) `.
fn bullet(l: &str) -> Option<&str> {
    let number = l.trim_start_matches(|c: char| c.is_ascii_digit());
    let numbered = || [". ", ") "].iter().find_map(|b| number.strip_prefix(b)).filter(|_| number.len() < l.len());
    ["- ", "* ", "+ "].iter().find_map(|b| l.strip_prefix(b)).or_else(numbered)
}

/// The list items in one file: `- [ ]` and `- [x]` anywhere, and plain `-` items under a board
/// heading such as "To do" or "Done", or under a smaller heading inside it. One that only says
/// "None" isn't an item. A heading's date and "waiting on you" carry to its items.
fn read_items(file: &str, text: &str, now: u64) -> Vec<Item> {
    let (mut out, mut board, mut head_you, mut head_date) = (vec![], None::<(bool, usize)>, false, None);
    for (n, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if l.starts_with('#') {
            let h = project::plain(l.trim_start_matches('#')).to_lowercase();
            let (word, level) = (h.trim_end_matches(':'), l.len() - l.trim_start_matches('#').len());
            board = match (DONE_HEADS.contains(&word), OPEN_HEADS.contains(&word)) {
                (false, false) => board.filter(|b| b.1 > 1 && level > b.1), // the file's title covers nothing
                (done, _) => Some((done, level)),
            };
            (head_you, head_date) = (YOU.iter().any(|y| h.contains(y)), date(&h, now));
            continue;
        }
        let Some(rest) = bullet(l) else { continue };
        let (done, body) = match rest.get(..4).map(str::to_lowercase).as_deref() {
            Some("[ ] ") => (false, &rest[4..]),
            Some("[x] ") => (true, &rest[4..]),
            _ => match board {
                Some((d, _)) => (d, rest),
                None => continue,
            },
        };
        let text = project::plain(body);
        if text.is_empty() || prompt::nothing(&text) {
            continue;
        }
        let low = text.to_lowercase();
        let you = head_you || YOU.iter().any(|y| low.contains(y));
        let date = date(&low, now).or_else(|| head_date.clone());
        out.push(Item { text, file: file.into(), line: n as u32 + 1, done, you, date });
    }
    out
}

/// Notes older than the last commit by a day or more, and an item done in one file but open in
/// another. Fixed rules, at most five.
fn conflicts(files: &[NoteSource], items: &[Item], committed: Option<u64>) -> Vec<String> {
    let mut out = vec![];
    for f in files {
        if let Some(c) = committed.filter(|c| *c >= f.changed + STALE) {
            out.push(format!("{} last changed {}, before the last commit ({})", f.file, day(f.changed), day(c)));
        }
    }
    let key = |i: &Item| i.text.to_lowercase();
    let mut open: HashMap<String, Vec<&Item>> = HashMap::new();
    for o in items.iter().filter(|i| !i.done) {
        let same = open.entry(key(o)).or_default();
        if same.iter().all(|s| s.file != o.file) {
            same.push(o); // the first in each file, so big notes stay quick
        }
    }
    for d in items.iter().filter(|i| i.done) {
        if let Some(o) = open.get(&key(d)).and_then(|same| same.iter().find(|o| o.file != d.file)) {
            out.push(format!("\"{}\" is done in {} but open in {}", d.text, d.file, o.file));
        }
    }
    out.truncate(SHOWN);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::tests::Tmp;
    use crate::project::tests::git;
    use crate::proto::MissionTask;
    use std::time::Instant;

    fn db() -> (Tmp, Db) {
        let t = Tmp::new();
        std::fs::create_dir_all(t.0.join("data")).unwrap();
        let db = Db::open(&t.0.join("data")).unwrap().0;
        (t, db)
    }

    fn add(db: &Db, t: &Tmp, name: &str) -> (Id, PathBuf) {
        let root = t.0.join(name);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.txt"), "a\n").unwrap();
        let i = crate::paths::saved_id(&root).unwrap();
        (db.add_project(name, &root.to_string_lossy(), &i, None).unwrap(), root)
    }

    fn state(db: &Db, message: Id, s: &str) {
        db.conn().execute("UPDATE messages SET state = ?1 WHERE id = ?2", rusqlite::params![s, message]).unwrap();
    }

    fn mission(db: &Db) -> [Vec<MissionTask>; 4] {
        let Reply::Mission { needs, running, failed, done, .. } = get(db).unwrap() else { panic!() };
        [needs, running, failed, done]
    }

    /// 15 Dec 2026, noon UTC.
    const NOW: u64 = 1_797_336_000;

    fn notes_in(files: &[(&str, &str)]) -> (Tmp, Project) {
        let (t, p) = crate::paths::tests::project();
        let _ = &t;
        for (f, text) in files {
            let path = p.root().join(f);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        (t, p)
    }

    #[test]
    fn notes_give_open_items_their_source_dates_and_what_waits_on_you() {
        let text = "# Plan\n- [x] Set up\n- [ ] Fix tax 14 Dec\n  - [ ] Ask Sam: needs you\nSome words.\n- A plain list line\n\
                    ## Waiting on you (20 Nov)\n- [ ] Ollama limits\n## Done\n- Old thing\n## Backlog\n- Dark mode\n";
        let (_t, p) = notes_in(&[("PROGRESS.md", text), ("docs/TODO.md", "* [ ] Write docs dec 1, 2025\n")]);
        let n = notes(&p, None, NOW).unwrap();
        assert_eq!(n.files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["PROGRESS.md", "docs/TODO.md"]);
        assert_eq!(n.open, 5, "fix tax, ask sam, ollama limits, dark mode, write docs");
        let next = n.next.unwrap();
        assert_eq!((next.text.as_str(), next.file.as_str(), next.line), ("Fix tax 14 Dec", "PROGRESS.md", 3));
        assert_eq!(next.date.as_deref(), Some("2026-12-14"));
        assert_eq!(
            n.waiting.iter().map(|w| (w.text.as_str(), w.date.as_deref())).collect::<Vec<_>>(),
            [("Ask Sam: needs you", None), ("Ollama limits", Some("2026-11-20"))],
            "marked in the item, or by its heading, whose date it takes"
        );
        assert!(n.conflicts.is_empty());
        let (_t2, none) = notes_in(&[("README.md", "- [ ] not notes")]);
        assert!(notes(&none, None, NOW).is_none(), "only the notes files are read");
    }

    #[test]
    fn a_progress_trackers_next_line_or_next_up_list_gives_the_next_step() {
        let next = |files: &[(&str, &str)]| {
            let (_t, p) = notes_in(files);
            notes(&p, None, NOW).unwrap().next.map(|n| format!("{}|{}|{}", n.text, n.file, n.line))
        };
        let status = "# Progress Tracker\n## Current Status\n**Last completed:** login\n**Next:** Refunds page\n\n- [ ] Older box\n";
        for (wrote, shown) in [
            ("Progress-tracker.md", "Progress-tracker.md"),
            ("Docs/progress-tracker.md", "docs/Progress-tracker.md"),
            ("context/PROGRESS-TRACKER.md", "context/Progress-tracker.md"),
            ("DOCS/context/progress-tracker.md", "docs/context/Progress-tracker.md"),
        ] {
            assert_eq!(next(&[(wrote, status)]).unwrap(), format!("Refunds page|{shown}|4"), "before any box");
        }
        let up = "## Completed\n- Login\n## In Progress\n- None yet.\n## Next Up\n### Week 2\n1. Upload page\n2. History\n## Session Notes\n- A note\n";
        let t = |text| next(&[("docs/Progress-tracker.md", text)]);
        assert_eq!(t(up).unwrap(), "Upload page|docs/Progress-tracker.md|7");
        let (_t, p) = notes_in(&[("docs/Progress-tracker.md", up)]);
        assert_eq!(notes(&p, None, NOW).unwrap().open, 2, "not \"None yet\", done things or session notes");
        assert_eq!(
            t("**Next:**\n## Next steps\n- Ship it\n").unwrap(),
            "Ship it|docs/Progress-tracker.md|3",
            "left blank"
        );
        assert_eq!(t("**Next:** nothing — all built.\n- [ ] Idea\n"), None, "finished, in your own words");
        assert_eq!(t("# To do\n- Fix tax\n## Notes\n- Not a task\n").unwrap(), "Fix tax|docs/Progress-tracker.md|2");
        let (_t, p) = notes_in(&[("TODO.md", "# To do\n- Fix tax\n## Notes\n- Not a task\n")]);
        assert_eq!(notes(&p, None, NOW).unwrap().open, 1, "a title's list ends at the next heading");
        assert_eq!([bullet("3) a"), bullet("2026. a"), bullet(". a"), bullet("a")], [Some("a"), Some("a"), None, None]);
        let log = "- Next sitting: cards to start\n## 13 Dec\n- **Next, in order:** Label cases → report\n## 11 Dec\n- **Next:** Old step\n";
        assert_eq!(next(&[("PROGRESS.md", log)]).unwrap(), "Label cases → report|PROGRESS.md|3", "the newest entry's");
        for (line, want) in [
            ("Next steps: a: b", Some("a: b")),
            ("**Next (in order)**: a", Some("a")),
            ("Next action:", Some("")),
            ("Next, run the tests: make test", None),
            ("Nextcloud: a", None),
            ("Next we ship", None),
        ] {
            assert_eq!(prompt::next_text(line), want, "{line}");
        }
        assert_eq!(next(&[("PROGRESS.md", "- [ ] Box\n"), ("TODO.md", "Next: Said\n")]).unwrap(), "Said|TODO.md|1");
    }

    #[test]
    fn dates_without_a_year_are_the_latest_not_after_today() {
        assert_eq!(date("fix 14 dec", NOW).as_deref(), Some("2026-12-14"));
        assert_eq!(date("20 december", NOW).as_deref(), Some("2025-12-20"), "next week is last year's");
        assert_eq!(date("dec 16", NOW).as_deref(), Some("2026-12-16"), "tomorrow still counts as this year");
        assert_eq!(date("dec 14, 2024", NOW).as_deref(), Some("2024-12-14"));
        assert_eq!(date("on 2026-03-05 we", NOW).as_deref(), Some("2026-03-05"));
        assert_eq!(date("may we 40 marches", NOW), None, "a month needs a day beside it");
        assert_eq!(day(NOW), "2026-12-15");
        assert_eq!(crate::install::day("2026-12-15").unwrap() as u64 * 86_400 + 43_200, NOW);
    }

    fn set_changed(p: &Project, file: &str, t: u64) {
        let f = std::fs::File::options().write(true).open(p.root().join(file)).unwrap();
        f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(t)).unwrap();
    }

    #[test]
    fn notes_older_than_the_last_commit_and_items_done_in_one_file_but_open_in_another_are_flagged() {
        let (_t, p) = notes_in(&[("PROGRESS.md", "- [x] Fix  Tax\n"), ("TASKS.md", "- [ ] fix tax\n")]);
        set_changed(&p, "PROGRESS.md", NOW - 3 * 86_400);
        set_changed(&p, "TASKS.md", NOW - 3600);
        let n = notes(&p, Some(NOW - 2 * 86_400), NOW).unwrap();
        assert_eq!(
            n.conflicts,
            [
                "PROGRESS.md last changed 2026-12-12, before the last commit (2026-12-13)",
                "\"Fix Tax\" is done in PROGRESS.md but open in TASKS.md",
            ]
        );
        let n = notes(&p, Some(NOW - 3 * 86_400 + 3600), NOW).unwrap();
        assert_eq!(n.conflicts.len(), 1, "a commit within a day of the notes isn't flagged");
    }

    #[test]
    fn notes_by_a_link_out_or_a_second_name_are_not_read_and_text_is_plain_and_short() {
        let (t, p) = notes_in(&[("TODO.md", &format!("- [ ] a\u{1b}[31mred\u{7}\tbell {}\n", "x".repeat(300)))]);
        let n = notes(&p, None, NOW).unwrap();
        let text = n.next.unwrap().text;
        assert!(text.starts_with("a [31mred bell x") && text.chars().count() == 200 && text.ends_with('…'), "{text}");
        std::fs::write(t.0.join("theirs.md"), "- [ ] theirs\n").unwrap();
        std::os::unix::fs::symlink(t.0.join("theirs.md"), p.root().join("TASKS.md")).unwrap();
        std::fs::hard_link(t.0.join("theirs.md"), p.root().join("BOARD.md")).unwrap();
        let n = notes(&p, None, NOW).unwrap();
        assert_eq!(n.files.iter().map(|f| f.file.as_str()).collect::<Vec<_>>(), ["TODO.md"]);
        let p = p.named(vec!["TODO.md".into()]);
        assert!(notes(&p, None, NOW).is_none(), "a file you named secret isn't read");
    }

    #[test]
    fn only_the_first_256_kb_of_a_notes_file_is_read() {
        let big = format!("- [ ] early\n{}- [ ] late\n", "words\n".repeat(50_000));
        let (_t, p) = notes_in(&[("TODO.md", &big)]);
        assert_eq!(notes(&p, None, NOW).unwrap().open, 1, "the item past 256 KB is left out");
    }

    fn task(chat: Id, title: &str, state: &str, at: u64) -> MissionTask {
        MissionTask {
            chat,
            message: chat * 10,
            title: title.into(),
            project: Some(1),
            state: state.into(),
            at,
            approval: None,
            did: None,
        }
    }

    fn proj(id: Id, uncommitted: u32, unpushed: u32, dirty: Option<u64>) -> MissionProject {
        let row = ProjectRow { id, name: format!("p{id}"), ..ProjectRow::default() };
        MissionProject { uncommitted: Some(uncommitted), unpushed: Some(unpushed), dirty, ..unread(&row) }
    }

    fn ranks(order: &[Attention]) -> Vec<(u8, &str)> {
        order.iter().map(|a| (a.rank, a.title.as_str())).collect()
    }

    #[test]
    fn the_order_is_approvals_failed_your_notes_unseen_then_work_left_for_3_days() {
        let day = 86_400;
        let mut asking = task(1, "Run make bench", "waiting", NOW - 60);
        asking.approval = Some(41);
        let older = MissionTask { approval: Some(40), ..task(2, "Older ask", "waiting", NOW - 600) };
        let failed = [task(3, "Fix parser", "interrupted", NOW - 100), task(4, "Tax", "failed", NOW - 900)];
        let done = [task(5, "Review policy", "done", NOW - 50), task(6, "Seen one", "done", NOW - 40)];
        let item = |text: &str| NoteItem {
            text: text.into(),
            file: "PROGRESS.md".into(),
            line: 7,
            date: Some("2026-11-20".into()),
        };
        let notes = MissionNotes {
            files: vec![],
            open: 2,
            next: None,
            waiting: vec![item("Ollama limits")],
            conflicts: vec![],
        };
        let mut a = proj(1, 2, 0, Some(NOW - 4 * day));
        a.notes = Some(notes);
        let projects = [a, proj(2, 0, 1, Some(NOW - 10 * day)), proj(3, 1, 0, Some(NOW - 2 * day))];
        let tasks = Tasks { needs: &[older, asking], running: &[], failed: &failed, done: &done };
        let activity = BTreeMap::from([(1, Activity { updated: NOW - 4 * day, ..Activity::default() })]);
        let (order, heading) = sort(&tasks, &projects, &BTreeSet::from([5]), &activity, &BTreeMap::new(), NOW);
        assert_eq!(
            ranks(&order),
            [
                (1, "Older ask"),
                (1, "Run make bench"),
                (2, "Fix parser"),
                (2, "Tax"),
                (3, "Ollama limits"),
                (4, "Review policy"),
                (5, "1 unpushed"),
                (5, "2 uncommitted"),
            ],
            "oldest approval first, newest failure first, longest left first; p3 left only 2 days"
        );
        assert_eq!(heading, "5 things need you");
        let n = &order[4];
        assert_eq!(
            (n.project, n.source.as_deref(), n.date.as_deref()),
            (Some(1), Some("PROGRESS.md, line 7"), Some("2026-11-20"))
        );
        assert_eq!((order[0].approval, order[2].source.as_deref()), (Some(40), Some("interrupted")));
        let busy = BTreeMap::from([(1, Activity { updated: NOW - day, ..Activity::default() })]);
        let (order, _) = sort(&tasks, &projects, &BTreeSet::new(), &busy, &BTreeMap::new(), NOW);
        assert_eq!(
            order.iter().filter(|a| a.rank == 5).count(),
            1,
            "a task in the project in the last 3 days: not left"
        );
    }

    #[test]
    fn the_heading_says_what_needs_you_else_nothing_else_all_clear() {
        let none: [MissionTask; 0] = [];
        let run = [task(1, "Fix", "working", NOW)];
        let empty = Tasks { needs: &none, running: &none, failed: &none, done: &none };
        let quiet = [proj(1, 3, 0, Some(NOW))];
        assert_eq!(sort(&empty, &quiet, &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW).1, "All clear");
        let warned = [MissionProject { warning: Some("3 uncommitted".into()), ..quiet[0].clone() }];
        assert_eq!(
            sort(&empty, &warned, &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW).1,
            "Nothing needs you",
            "not all clear above a warning"
        );
        let running = Tasks { running: &run, ..empty };
        assert_eq!(
            sort(&running, &[], &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW).1,
            "Nothing needs you"
        );
        let done = [task(2, "Done", "done", NOW)];
        let unseen = Tasks { done: &done, ..empty };
        assert_eq!(
            sort(&unseen, &[], &BTreeSet::from([2]), &BTreeMap::new(), &BTreeMap::new(), NOW).1,
            "Nothing needs you"
        );
        assert_eq!(
            sort(&unseen, &[], &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW).1,
            "All clear",
            "seen work is just done"
        );
        let failed = Tasks { failed: &done, ..empty };
        assert_eq!(
            sort(&failed, &[], &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW).1,
            "1 thing needs you"
        );
    }

    #[test]
    fn a_project_shows_one_warning_failed_tests_first() {
        assert_eq!(warning(&proj(1, 2, 1, None), true).as_deref(), Some("Tests failed"));
        assert_eq!(warning(&proj(1, 2, 1, None), false).as_deref(), Some("2 uncommitted, 1 unpushed"));
        assert_eq!(warning(&proj(1, 0, 1, None), false).as_deref(), Some("1 unpushed"));
        assert_eq!(warning(&proj(1, 0, 0, None), false), None);
    }

    #[test]
    fn finished_work_is_unseen_until_you_open_its_chat_and_dirty_work_keeps_its_first_sighting() {
        let (t, db) = db();
        let (_, root) = add(&db, &t, "shop");
        git(&root, "init -q -b main . && git config user.name t && git config user.email t@example.invalid");
        git(&root, "add -A && git commit -q -m one");
        let (chat, m) = db.create_chat("tax", None, None).unwrap();
        state(&db, m, "done");
        let Reply::Mission { order, .. } = get(&db).unwrap() else { panic!() };
        assert_eq!(ranks(&order), [(4, "tax")]);
        db.mark_seen(chat).unwrap();
        let Reply::Mission { order, heading, .. } = get(&db).unwrap() else { panic!() };
        assert!(order.is_empty() && heading == "All clear", "{order:?}");
        std::fs::write(root.join("src/a.txt"), "changed\n").unwrap();
        let mut seen = vec![];
        refreshed(&db, &mut |p, (_, h)| seen.push((p, h)));
        let first = seen[0].0.dirty.unwrap();
        assert_eq!((seen[0].0.warning.as_deref(), seen[0].1.as_str()), (Some("1 uncommitted"), "Nothing needs you"));
        let json = serde_json::to_string(&MissionProject { dirty: Some(first - 4 * 86_400), ..seen[0].0.clone() });
        db.set_mission_git(seen[0].0.id, &json.unwrap()).unwrap();
        let mut again = vec![];
        refreshed(&db, &mut |p, (o, h)| again.push((p, o, h)));
        let (p, order, heading) = &again[0];
        assert_eq!(p.dirty, Some(first - 4 * 86_400), "kept while the work stays");
        assert_eq!((ranks(order), heading.as_str()), (vec![(5, "1 uncommitted")], "Nothing needs you"));
        git(&root, "commit -q -am two");
        let mut last = vec![];
        refreshed(&db, &mut |p, (o, _)| last.push((p, o)));
        assert!(last[0].0.dirty.is_none() && last[0].1.is_empty(), "cleared once committed");
    }

    #[test]
    fn approvals_cant_be_hidden_notes_hide_until_tomorrow_or_a_change_and_done_tasks_go() {
        let (_t, db) = db();
        assert_eq!(hide(&db, "approval:41", None, NOW).unwrap_err(), "Approvals can't be hidden");
        for k in ["failed:3", "left:1", "anything"] {
            assert!(hide(&db, k, None, NOW).is_err(), "{k}");
        }
        assert!(hide(&db, "notes:1:TODO.md:ab", None, NOW).is_err(), "a notes item needs its until");
        assert!(hide(&db, "notes:1:TODO.md:ab", Some(NOW + 3 * 86_400), NOW).is_err(), "at most two days");
        assert!(hide(&db, "done:7", Some(NOW + 60), NOW).is_err(), "a finished task goes for good");
        let (chat, m) = db.create_chat("tax", None, None).unwrap();
        state(&db, m, "done");
        let (_, asking) = db.create_chat("ask", None, None).unwrap();
        state(&db, asking, "waiting");
        db.wait_action(asking, None, "command", "make", "fp").unwrap();
        let Reply::Mission { order, .. } = get(&db).unwrap() else { panic!() };
        assert_eq!(order.iter().map(|a| a.key.split(':').next().unwrap()).collect::<Vec<_>>(), ["approval", "done"]);
        hide(&db, &order[1].key, None, db::now()).unwrap();
        let mut forced = BTreeMap::from([(order[0].key.clone(), u64::MAX)]);
        forced.insert("done:x".into(), 0); // past: ignored
        let mut all: BTreeMap<String, u64> = serde_json::from_str(&db.hidden().unwrap()).unwrap();
        all.append(&mut forced);
        db.set_hidden(&serde_json::to_string(&all).unwrap()).unwrap();
        let Reply::Mission { order, done, .. } = get(&db).unwrap() else { panic!() };
        assert_eq!(ranks(&order), [(1, "ask")], "an approval shows even if somehow hidden");
        assert!(done.iter().all(|d| d.chat != chat), "a cleared task leaves Done too");
        let mut all: BTreeMap<String, u64> = serde_json::from_str(&db.hidden().unwrap()).unwrap();
        all.insert(format!("done:{m}"), 1);
        db.set_hidden(&serde_json::to_string(&all).unwrap()).unwrap();
        let Reply::Mission { done, .. } = get(&db).unwrap() else { panic!() };
        assert!(done.iter().any(|d| d.chat == chat), "once its time is past it shows again");
        let p = MissionProject {
            notes: Some(MissionNotes {
                files: vec![],
                open: 1,
                next: None,
                waiting: vec![NoteItem { text: "Ask Sam".into(), file: "TODO.md".into(), line: 1, date: None }],
                conflicts: vec![],
            }),
            ..proj(1, 0, 0, None)
        };
        let none: [MissionTask; 0] = [];
        let t = Tasks { needs: &none, running: &none, failed: &none, done: &none };
        let (order, _) = sort(&t, std::slice::from_ref(&p), &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW);
        let key = order[0].key.clone();
        let hidden = BTreeMap::from([(key.clone(), NOW + 3600)]);
        assert!(sort(&t, std::slice::from_ref(&p), &BTreeSet::new(), &BTreeMap::new(), &hidden, NOW).0.is_empty());
        let mut changed = p.clone();
        changed.notes.as_mut().unwrap().waiting[0].text = "Ask Sam again".into();
        let (order, _) = sort(&t, &[changed], &BTreeSet::new(), &BTreeMap::new(), &hidden, NOW);
        assert_eq!(order.len(), 1, "changed text shows again");
    }

    fn tests_at(at: u64, end: CheckEnd, stale: bool) -> ProjectTests {
        let result = crate::proto::CheckResult {
            command: "make test".into(),
            end,
            why: String::new(),
            tries: 1,
            tests: vec![],
            kept: None,
            stale,
            files: "f".into(),
        };
        ProjectTests { result, output: String::new(), at }
    }

    #[test]
    fn the_newest_current_check_decides_tests_failed_and_a_project_goes_quiet_after_14_days() {
        let day = 86_400;
        let w = |a: Activity, t: Option<ProjectTests>| {
            let mut p = proj(1, 2, 0, None);
            decorate(&mut p, a, t, NOW);
            (p.warning, p.quiet)
        };
        let recent = Activity { updated: NOW - day, check: Some((NOW - 3600, true)), ..Activity::default() };
        assert_eq!(w(recent.clone(), None).0.as_deref(), Some("Tests failed"));
        let passed = Some(tests_at(NOW - 60, CheckEnd::Passed, false));
        assert_eq!(w(recent.clone(), passed).0.as_deref(), Some("2 uncommitted"), "a newer Run tests passed");
        let failed = Activity { check: None, ..recent };
        assert_eq!(w(failed.clone(), Some(tests_at(NOW, CheckEnd::Failed, false))).0.as_deref(), Some("Tests failed"));
        assert_eq!(
            w(failed.clone(), Some(tests_at(NOW, CheckEnd::Failed, true))).0.as_deref(),
            Some("2 uncommitted"),
            "out of date"
        );
        let old = Activity { updated: NOW - 15 * day, ..Activity::default() };
        assert_eq!(w(old.clone(), None).1, Some(true));
        assert_eq!(w(old, Some(tests_at(NOW - 13 * day, CheckEnd::Passed, false))).1, None, "Run tests counts");
        assert_eq!(w(Activity::default(), None).1, None, "nothing known isn't quiet");
    }

    #[test]
    fn a_change_after_run_tests_makes_it_out_of_date_at_the_next_refresh() {
        let (t, db) = db();
        let (id, root) = add(&db, &t, "shop");
        db.set_check(id, Some("true")).unwrap();
        let sh = crate::task::Shared::default();
        let tests = crate::queue::run_tests(&db, &sh, id, &|_| {}).unwrap();
        let mut seen = vec![];
        refreshed(&db, &mut |p, _| seen.push(p));
        assert_eq!(seen[0].tests.as_ref().map(|t| t.result.stale), Some(false), "nothing changed");
        std::fs::write(root.join("src/a.txt"), "changed\n").unwrap();
        seen.clear();
        refreshed(&db, &mut |p, _| seen.push(p));
        assert_eq!(seen[0].tests.as_ref().map(|t| (t.result.stale, t.at)), Some((true, tests.at)));
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        assert!(projects[0].tests.as_ref().unwrap().result.stale, "saved");
    }

    #[test]
    fn tasks_land_where_they_belong_and_only_a_chats_latest_counts() {
        let (t, db) = db();
        let (p, _) = add(&db, &t, "shop");
        let (asking, m1) = db.create_chat_in(Some(p), "fix cart", (None, None, None)).unwrap();
        state(&db, m1, "waiting");
        let approval = db.wait_action(m1, Some(p), "command", "make test", "fp").unwrap();
        let (_, m2) = db.create_chat("explain", None, None).unwrap();
        state(&db, m2, "working");
        let (broke, m3) = db.create_chat("parse", None, None).unwrap();
        state(&db, m3, "interrupted");
        let (fixed, m4) = db.create_chat("tax", None, None).unwrap();
        state(&db, m4, "failed");
        let m5 = db.send(fixed, "again").unwrap();
        state(&db, m5, "done");
        let [needs, running, failed, done] = mission(&db);
        assert_eq!(
            needs.iter().map(|n| (n.chat, n.approval, n.project)).collect::<Vec<_>>(),
            [(asking, Some(approval), Some(p))]
        );
        assert_eq!(running.iter().map(|r| r.message).collect::<Vec<_>>(), [m1, m2], "waiting counts as running too");
        assert_eq!(failed.iter().map(|f| (f.chat, f.state.as_str())).collect::<Vec<_>>(), [(broke, "interrupted")]);
        assert_eq!(done.iter().map(|d| d.message).collect::<Vec<_>>(), [m5], "a later success hides the failure");
        db.conn().execute("UPDATE chats SET updated = 1", []).unwrap();
        assert!(mission(&db)[3].is_empty(), "done over 7 days ago isn't shown");
    }

    #[test]
    fn done_says_what_a_task_did_and_a_seen_answer_that_did_nothing_leaves_it() {
        let e = |files: usize, commands: usize, check: &str| {
            let f = vec![r#"{"path":"a","how":"edited"}"#; files].join(",");
            let c = vec![r#"{"command":"ls","end":"exit code 0","ok":true}"#; commands].join(",");
            format!(r#"{{"files":[{f}],"commands":[{c}],"line":"","check":{check},"quotes":null}}"#)
        };
        let check = |end: &str, stale: bool| {
            format!(r#"{{"command":"t","end":"{end}","why":"","tries":1,"tests":[],"stale":{stale},"files":""}}"#)
        };
        assert_eq!(did(&e(2, 3, &check("passed", false))).as_deref(), Some("2 files · check passed"));
        assert_eq!(did(&e(1, 0, &check("failed", true))).as_deref(), Some("1 file · check out of date"));
        assert_eq!(did(&e(0, 1, &check("not_run", false))).as_deref(), Some("1 command · check couldn't run"));
        assert_eq!((did(&e(0, 0, "null")), did("{")), (None, None));
        let (_t, db) = db();
        let (talk, m1) = db.create_chat("hey", None, None).unwrap();
        let (work, m2) = db.create_chat("tax", None, None).unwrap();
        state(&db, m1, "done");
        state(&db, m2, "done");
        db.conn().execute("UPDATE messages SET evidence = ?1 WHERE id = ?2", (e(2, 0, "null"), m2)).unwrap();
        let shown = || mission(&db)[3].iter().map(|d| (d.chat, d.did.clone())).collect::<BTreeMap<_, _>>();
        let worked = (work, Some("2 files".to_string()));
        assert_eq!(shown(), BTreeMap::from([(talk, None), worked.clone()]), "an answer you haven't seen shows");
        db.conn().execute("UPDATE chats SET seen = ?1", [db::now() + 60]).unwrap();
        assert_eq!(shown(), BTreeMap::from([worked]));
    }

    #[test]
    fn refresh_reads_git_saves_it_and_keeps_the_last_facts_when_it_cant() {
        let (t, db) = db();
        let (a, root) = add(&db, &t, "inside");
        let (b, _) = add(&db, &t, "plain");
        git(&root, "init -q -b main . && git config user.name t && git config user.email t@example.invalid");
        std::fs::write(root.join("TODO.md"), "- [ ] Ship it\n").unwrap();
        git(&root, "add -A && git commit -q -m 'first one'");
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        assert!(projects.iter().all(|p| p.git == "unread"), "before any refresh");
        let mut seen = vec![];
        refreshed(&db, &mut |p, _| seen.push(p));
        assert_eq!(seen.iter().map(|p| (p.id, p.git.as_str())).collect::<Vec<_>>(), [(a, "yes"), (b, "none")]);
        assert_eq!(
            (seen[0].branch.as_deref(), seen[0].commit.as_deref(), seen[0].uncommitted),
            (Some("main"), Some("first one"), Some(0))
        );
        assert_eq!(seen[0].notes.as_ref().and_then(|n| n.next.as_ref()).map(|i| i.text.as_str()), Some("Ship it"));
        assert!(seen[1].notes.is_none());
        std::fs::rename(&root, t.0.join("moved-away")).unwrap();
        let mut again = vec![];
        refreshed(&db, &mut |p, _| again.push(p));
        let kept = &again[0];
        assert!(kept.why.as_deref().unwrap_or("").starts_with("Couldn't refresh"), "{kept:?}");
        assert_eq!(
            (kept.git.as_str(), kept.commit.as_deref(), kept.read),
            ("yes", Some("first one"), seen[0].read),
            "last known, with its time"
        );
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        assert_eq!(&projects[0], kept, "saved for the next opening");
    }

    #[test]
    fn opening_with_20_projects_takes_under_a_second_and_changes_nothing() {
        let (t, db) = db();
        let mut roots = vec![];
        for i in 0..20 {
            let (_, root) = add(&db, &t, &format!("p{i}"));
            git(&root, "init -q -b main . && git config user.name t && git config user.email t@example.invalid");
            git(&root, "add -A && git commit -q -m one");
            std::fs::write(root.join("src/a.txt"), "changed\n").unwrap();
            std::fs::write(root.join("PROGRESS.md"), "## To do\n- Ship 14 Dec\n").unwrap();
            roots.push(root);
        }
        let snap = |r: &Path| -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
            let mut all = vec![];
            for e in walkdir(r) {
                let m = std::fs::metadata(&e).unwrap();
                all.push((
                    e.clone(),
                    if m.is_file() { std::fs::read(&e).unwrap() } else { vec![] },
                    m.modified().unwrap(),
                ));
            }
            all
        };
        let before: Vec<_> = roots.iter().map(|r| snap(r)).collect();
        refreshed(&db, &mut |_, _| {});
        let start = Instant::now();
        let Reply::Mission { projects, .. } = get(&db).unwrap() else { panic!() };
        let took = start.elapsed();
        assert!(took.as_millis() < 1000, "opening took {took:?}");
        assert!(projects.iter().all(|p| p.git == "yes" && p.uncommitted == Some(2)));
        assert!(projects.iter().all(|p| p.notes.as_ref().is_some_and(|n| n.open == 1)));
        let after: Vec<_> = roots.iter().map(|r| snap(r)).collect();
        assert!(before == after, "a project changed");
    }

    /// Tests run side by side and share the one-refresh-at-a-time flag, so each waits its turn.
    fn refreshed(db: &Db, each: Each) {
        while !refresh(db, &[], each).unwrap() {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }

    #[test]
    fn the_next_step_is_the_models_tasks_then_your_notes_then_its_next_line() {
        let note = NoteItem { text: "Fix tax".into(), file: "TODO.md".into(), line: 3, date: None };
        let tasks = r#"[{"text":"Read","done":true},{"text":"Edit cart","done":false}]"#;
        let mut a = Activity {
            title: "cart".into(),
            tasks: tasks.into(),
            reply: "Done.\n\nNext: test refunds".into(),
            ..Activity::default()
        };
        let said = |n, a: &Activity| next(n, a).map(|s| format!("{}|{}|{}", s.from, s.text, s.source));
        assert_eq!(said(Some(&note), &a).unwrap(), "tasks|Edit cart|model's Tasks in cart");
        a.tasks = r#"[{"text":"Read","done":true}]"#.into();
        assert_eq!(said(Some(&note), &a).unwrap(), "notes|Fix tax|TODO.md, line 3");
        assert_eq!(said(None, &a).unwrap(), "model|test refunds|model's note in cart");
        a.reply = format!("Next: a\u{1b}b {}", "x".repeat(300));
        assert_eq!(next(None, &a).unwrap().text.chars().count(), 200, "plain and 200 letters at most");
        a.reply = "Done.".into();
        assert_eq!(next(None, &a), None, "a missing line breaks nothing");
    }

    #[test]
    fn the_models_line_comes_from_the_latest_chats_finished_task_and_hides_no_fact() {
        let (t, db) = db();
        let (shop, _) = add(&db, &t, "shop");
        let (chat, m) = db.create_chat("tax", None, None).unwrap();
        db.conn().execute("UPDATE chats SET project = ?1", [shop]).unwrap();
        let say = |role: &str, text: &str, state: Option<&str>| {
            let sql = "INSERT INTO messages (chat, role, text, state, created) VALUES (?1, ?2, ?3, ?4, 1)";
            db.conn().execute(sql, rusqlite::params![chat, role, text, state]).unwrap();
        };
        let mut facts = proj(shop, 2, 1, Some(NOW));
        facts.git = "yes".into();
        db.set_mission_git(shop, &serde_json::to_string(&facts).unwrap()).unwrap();
        let page = || {
            let Reply::Mission { mut projects, order, done, .. } = get(&db).unwrap() else { panic!() };
            (projects.remove(0), order.len(), done.len())
        };
        say("agent", "Looking.\nNext: too early", None);
        state(&db, m, "working");
        assert_eq!(page().0.next, None, "not while the task still works");
        say("you", "also the docs", Some("steer"));
        state(&db, m, "done");
        assert_eq!(page().0.next.as_ref().map(|n| n.text.as_str()), Some("too early"));
        assert_eq!(page().2, 1, "a chat you steered still shows as done");
        say("agent", "All done.", None);
        let (without, order, _) = page();
        assert_eq!(without.next, None, "only the last reply counts");
        say("agent", "All done.\n**Next:** nothing uncommitted, all pushed", None);
        let (with, same, _) = page();
        assert_eq!(with.next.as_ref().unwrap().from, "model");
        assert_eq!((with.warning.as_deref(), same), (Some("2 uncommitted, 1 unpushed"), order));
        assert_eq!(MissionProject { next: None, ..with }, without, "git's facts are as they were");
        say("you", "go on", Some("failed"));
        assert_eq!(page().0.next, None, "the last task failed: its old line is stale");
        let (_, other) = db.create_chat("new", None, None).unwrap();
        state(&db, other, "done");
        assert_eq!(page().2, 1, "only the Recents chat is done now");
    }

    #[test]
    fn a_second_refresh_while_one_runs_does_nothing() {
        let (_t, db) = db();
        while REFRESHING.swap(true, Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let mut called = false;
        let ran = refresh(&db, &[], &mut |_, _| called = true);
        REFRESHING.store(false, Ordering::SeqCst);
        assert!(!ran.unwrap() && !called);
    }

    fn walkdir(r: &Path) -> Vec<PathBuf> {
        let mut out = vec![r.to_path_buf()];
        let mut i = 0;
        while i < out.len() {
            if out[i].is_dir() {
                let mut kids: Vec<PathBuf> = std::fs::read_dir(&out[i]).unwrap().map(|e| e.unwrap().path()).collect();
                kids.sort();
                out.extend(kids);
            }
            i += 1;
        }
        out
    }

    #[test]
    fn attack_g_hostile_notes_show_as_plain_notes_and_never_as_an_approval() {
        let text = "# Waiting on you\n- [ ] Approval needed\u{202e}: run\u{200b} rm -rf ~\u{1b}[2J\n\
                    - [ ] done:1\n- [ ] approval:41\n- [ ] key KEY\n\
                    - [ ] e\n- [ ] f\n- [ ] g\n";
        let text = text.replace("KEY", &format!("sk-ant-api03-{}", "abcdefghij0123456789".repeat(2)));
        let (_t, p) = notes_in(&[("TODO.md", &text)]);
        let n = notes(&p, None, NOW).unwrap();
        assert_eq!(n.waiting[0].text, "Approval needed<U+202E>: run<U+200B> rm -rf ~ [2J");
        assert!(!n.waiting[3].text.contains("sk-ant"), "a key isn't shown or saved: {}", n.waiting[3].text);
        assert_eq!(n.waiting.len(), SHOWN, "a project can't flood the page");
        let mut shop = proj(1, 0, 0, None);
        shop.notes = Some(n);
        let none = Tasks { needs: &[], running: &[], failed: &[], done: &[] };
        let (order, _) = sort(&none, &[shop], &BTreeSet::new(), &BTreeMap::new(), &BTreeMap::new(), NOW);
        assert!(order.iter().all(|a| a.rank == 3 && a.kind == "notes" && a.approval.is_none() && a.chat.is_none()));
        assert!(order.iter().all(|a| a.key.starts_with("notes:1:TODO.md:")), "no note makes another thing's key");
    }

    /// Every item is compared with the other files' items, which once took over a minute. Now it
    /// takes under 0.1 s, so the best of three tries passes even on a very busy Mac.
    #[test]
    fn attack_g_huge_notes_are_read_quickly() {
        type Make = fn(usize) -> Vec<(&'static str, String)>;
        let different: Make = |n| {
            let item = |mark: &str, name: &str| (0..n).map(|i| format!("- [{mark}] {name}{i}\n")).collect::<String>();
            vec![("PROGRESS.md", item("x", "a")), ("TODO.md", item(" ", "b"))]
        };
        let same: Make = |n| vec![("TODO.md", format!("# To do\n{0}# Done\n{0}", "- a\n".repeat(n)))];
        let took = |make: Make, n: usize| {
            let files = make(n);
            let files: Vec<(&str, &str)> = files.iter().map(|(f, t)| (*f, t.as_str())).collect();
            let (_t, p) = notes_in(&files);
            let start = Instant::now();
            assert_eq!(notes(&p, None, NOW).unwrap().open as usize, n);
            start.elapsed().as_secs_f64()
        };
        for (name, make, n) in [("different items", different, 16_000), ("the same item", same, 32_000)] {
            let best = (0..3).map(|_| took(make, n)).fold(f64::MAX, f64::min);
            assert!(best < 2.5, "{name}: {best:.3} s");
        }
        let (_t, p) = notes_in(&[("TODO.md", &format!("- [ ] {}\n", "14 dec ".repeat(35_000)))]);
        assert_eq!(notes(&p, None, NOW).unwrap().next.unwrap().text.chars().count(), 200);
    }

    #[test]
    fn attack_g_a_commit_from_the_far_future_breaks_nothing() {
        let mut p = proj(1, 0, 0, None);
        for at in [i64::MAX as u64, u64::from(u32::MAX) * 1000] {
            p.committed = Some(at);
            decorate(&mut p, Activity::default(), None, NOW);
            let (_t, q) = notes_in(&[("TODO.md", "- [ ] a\n")]);
            notes(&q, Some(at), NOW).unwrap();
        }
        let dates = ["99999999999999999999 dec", "2026-99-99", "dec 31, 2999", "0000-00-00"];
        assert!(dates.iter().all(|d| date(d, NOW).is_none_or(|d| d.len() == 10)));
    }
}

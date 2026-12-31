//! The messages between the app and the core: one JSON object per line, at most 1 MB.
//! Asks come from the app (`{"id":41,"ask":"chat.send",...}`); each gets one answer
//! (`{"id":41,"ok":{...}}` or `{"id":41,"err":{"code":...,"text":...}}`). Events come from
//! the core (`{"event":"text",...}`). Asks are read strictly: an unknown ask, an unknown field
//! or a wrong type is refused, never guessed at. A missing field and `null` both mean none.
//! Examples: samples/messages.json.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Longest line either side may send, not counting the newline.
pub const MAX_LINE: usize = 1 << 20;

pub type Id = u64;

/// An enum written as lowercase words: `Effort::Low` is `"low"`, `AcceptEdits` is `"accept_edits"`.
macro_rules! words {
    ($(#[$doc:meta])* $name:ident: $($v:ident),+) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($v),+ }
    };
}

/// A struct read strictly: a field it doesn't have is refused.
macro_rules! record {
    ($(#[$doc:meta])* $name:ident { $($field:ident: $t:ty),* $(,)? }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $t),* }
    };
}

words!(Effort: Low, Medium, High, Off, On);
words!(
    /// A message's state. The message is the task (docs/backend/1-RUNTIME.md section 4).
    State: Queued, Loading, Working, Waiting, Done, Stopped, Failed, Interrupted
);
// `Steer`: a steering message of yours the model has read (F12), not a task of its own.
words!(Role: User, Assistant, Tool, Divider, Steer, Check, Summary);
words!(EngineKind: Llama, Ollama);

// ---- Asks ----

record!(NoFields {});
record!(
    /// `files`: what you attached with `@` or by dropping (F15), in a project chat only.
    /// `anyway`: you chose Load Anyway when you picked its model.
    ChatCreate {
        text: String,
        model: Option<String>,
        effort: Option<Effort>,
        project: Option<Id>,
        mode: Option<ChatMode>,
        files: Option<Vec<Attach>>,
        anyway: Option<bool>,
    }
);
record!(
    /// One step in the model's task list; only the model adds, ticks and removes them.
    TaskItem { text: String, done: bool }
);
record!(
    /// `anyway`: you pressed Load Anyway, so this task loads the chat's model though it
    /// doesn't fit (Backend 3 section 4).
    ChatSend { chat: Id, text: String, files: Option<Vec<Attach>>, anyway: Option<bool> }
);
record!(
    /// A file or folder you attached, by its path in the project. `from` and `to` are the lines
    /// of `@cart.py:20-60`, counted from 1; a folder gives only its names. In Recents, `path` is
    /// the file's name and `text` its contents, read by the app from the Mac's file window (F6).
    Attach { path: String, from: Option<usize>, to: Option<usize>, text: Option<String> }
);
/// At most this many files go with one message.
pub const ATTACH_MOST: usize = 20;
record!(
    /// The `@` picker: names in the project matching `text`, recent first, ignored ones left out.
    FilesFind { project: Id, text: String }
);
record!(
    /// The Files panel opening a folder ("." is the top); `chat` marks what its tasks changed.
    FilesList { project: Id, path: String, chat: Option<Id> }
);
record!(
    /// The Files panel showing one file, up to 2 MB.
    FilesRead { project: Id, path: String }
);
record!(
    /// One name in a folder. `ignored`: by `.gitignore`; `change`: "edited" or "created" by
    /// the chat's tasks; `secret`: it won't preview.
    Entry { name: String, folder: bool, secret: bool, ignored: bool, change: Option<String> }
);
record!(
    /// One name `@` found. `secret`: attaching it asks first; `size` is in bytes.
    Found { path: String, folder: bool, secret: bool, size: u64 }
);
record!(
    /// 50 messages at a time, the newest first, older than `before` if given.
    ChatOpen { chat: Id, before: Option<Id> }
);
// The three modes (GUARDRAILS section 6): only `chat.set`, sent by your click, changes one.
words!(ChatMode: Manual, Plan, AcceptEdits);
type Opt<T> = Option<T>;
record!(
    /// `project` moves a Recents chat into a project. `anyway`: with `model`, you chose Load Anyway,
    /// for the chat's next task; a model picked without it takes back an earlier one.
    ChatSet {
        chat: Id,
        title: Opt<String>,
        model: Opt<String>,
        effort: Opt<Effort>,
        mode: Opt<ChatMode>,
        project: Opt<Id>,
        anyway: Opt<bool>,
    }
);
record!(
    /// Whether a model would load now, asked as you pick it (Backend 3 section 4).
    ModelFit { model: String }
);
record!(
    /// A folder you chose in the Mac's folder window. Without `save` it's only looked at. `notes`
    /// approves the notes you were shown, by fingerprint; `again` points a missing project here.
    ProjectAdd { path: String, save: Opt<bool>, notes: Opt<String>, again: Opt<Id> }
);
record!(
    /// Rename, or approve notes by fingerprint ("" turns them off). With neither, it looks again.
    /// `secrets` replaces the secret names you added. `check` is the check command's exact text
    /// ("" turns it off). `env` is the switch "Commands may read .env files"; after turning it off,
    /// `env_confirm` says you know copies may remain, so new chats may browse again. `forget`
    /// removes the "always allow" rule for that exact command (GUARDRAILS sections 8 and 11).
    ProjectSet {
        project: Id,
        name: Opt<String>,
        notes: Opt<String>,
        secrets: Opt<Vec<String>>,
        check: Opt<String>,
        env: Opt<bool>,
        env_confirm: Opt<bool>,
        forget: Opt<String>,
    }
);
record!(ProjectRef { project: Id });
record!(
    /// Allow (`keep`) or Deny for tests a chat's latest task changed, on your message that began
    /// it. Deny puts them back and runs the check again (GUARDRAILS section 16).
    TestsAnswer { message: Id, keep: bool }
);
record!(
    /// Mission Control's facts. `saved`: only those, without reading git again.
    MissionGet { saved: Option<bool> }
);
record!(
    /// Hides one thing in Mission Control by its `key` (F19): a notes item until `until` or until
    /// it changes, or a finished task. Approvals can't be hidden.
    MissionHide { key: String, until: Option<u64> }
);
record!(
    /// "Undo to here" on one of your messages, or on an undo's divider to undo the undo.
    UndoPreview { message: Id }
);
record!(
    /// Undo to here. `take` lists files you edited since that you chose to restore anyway.
    UndoApply { message: Id, take: Vec<String> }
);
words!(
    /// What undo does to a file: its old version back, to the Trash (the agent made it), or
    /// made again (the agent deleted it).
    UndoChange: Restore, Remove, Recreate
);
record!(
    /// One file undo would change. `conflict`: you edited it since, so it's left alone unless
    /// you choose it. `gone`: its copy is past 24 hours, so it can't be restored.
    UndoItem { path: String, change: UndoChange, conflict: bool, gone: bool }
);
// Your answer, naming the approval and the exact action you saw: anything else is a Deny or nothing.
// A plan card's answers are Manual or AcceptEdits (approve, and go on in that mode) or Deny (keep planning).
// Site: allow this click, and other ordinary clicks on its site for this chat (GUARDRAILS section 13).
words!(Choice: Allow, Always, Deny, Manual, AcceptEdits, Site);
record!(AnswerAsk { approval: String, fingerprint: String, say: Choice });
record!(ChatRef { chat: Id });
record!(
    /// Browser on or off for a chat (F22). `accept` is the fingerprint of neo's changed tools,
    /// as you were shown them.
    ChatBrowse { chat: Id, on: bool, accept: Option<String> }
);
record!(InstallPackage { name: String, version: String });
record!(
    /// Check on an install card (F25): the card's tool and packages, checked again here.
    InstallCheck { tool: String, packages: Vec<InstallPackage> }
);
record!(
    /// One package's audit. A fact left out is "Unknown", never "safe".
    PackageFacts {
        name: String,
        version: String,
        age_days: Option<i64>,
        licence: Option<String>,
        problems: Option<Vec<String>>,
        script: Option<bool>,
        warnings: Vec<String>,
    }
);
record!(
    /// A task in Mission Control (F19): a chat's latest task, or with `approval`, the approval
    /// waiting in it. `at`: when it was asked, started or ended, in Unix seconds. `did`: "2 files ·
    /// check passed", from the app's record of it; none if it changed and ran nothing.
    MissionTask {
        chat: Id,
        message: Id,
        title: String,
        project: Option<Id>,
        state: String,
        at: u64,
        approval: Option<Id>,
        did: Option<String>,
    }
);
record!(
    /// A project's next step. `from`: "tasks" (the model's list), "notes" (yours) or "model" (its
    /// "Next:" line, F20); `source` says where in words.
    NextStep { text: String, from: String, source: String }
);
record!(
    #[derive(Default)]
    /// A project in Mission Control, with git facts from read-only git. `git`: "yes", "none" (not
    /// in git), "failed" (`why` says why) or "unread" (not yet). `read`: when, in Unix seconds.
    MissionProject {
        id: Id,
        name: String,
        git: String,
        branch: Option<String>,
        commit: Option<String>,
        committed: Option<u64>,
        uncommitted: Option<u32>,
        unpushed: Option<u32>,
        why: Option<String>,
        read: Option<u64>,
        notes: Option<MissionNotes>,
        // When uncommitted or unpushed work was first seen, while it lasts; `warning`: the one shown.
        dirty: Option<u64>,
        warning: Option<String>,
        tests: Option<ProjectTests>,
        quiet: Option<bool>,
        next: Option<NextStep>,
    }
);
record!(
    /// The last Run tests in a project: its result, the end of its output, and when it ran.
    /// `result.stale`: files have changed since, as Mission Control last read the project.
    ProjectTests { result: CheckResult, output: String, at: u64 }
);
record!(
    /// One thing in Mission Control's order of importance (F19), most important first. `rank`:
    /// 1 approval, 2 failed or interrupted, 3 notes waiting on you, 4 finished and not seen,
    /// 5 uncommitted or unpushed work left for 3 days. `kind`: approval, failed, notes, unseen, left.
    Attention {
        key: String,
        rank: u8,
        kind: String,
        title: String,
        project: Option<Id>,
        chat: Option<Id>,
        message: Option<Id>,
        approval: Option<Id>,
        at: Option<u64>,
        source: Option<String>,
        date: Option<String>,
    }
);
record!(
    /// What the project's notes say (F19): the files read, the first open item, items marked as
    /// waiting on you, and where notes disagree with git or with each other. Shown, never obeyed.
    MissionNotes { files: Vec<NoteSource>, open: u32, next: Option<NoteItem>, waiting: Vec<NoteItem>, conflicts: Vec<String> }
);
record!(
    /// A notes file and when it last changed.
    NoteSource { file: String, changed: u64 }
);
record!(
    /// One item from the notes, with its source; `date` is the one written in it, `YYYY-MM-DD`.
    NoteItem { text: String, file: String, line: u32, date: Option<String> }
);
record!(
    /// Markdown, to a file you chose in the Mac's save window.
    ChatExport { chat: Id, path: String }
);
record!(
    /// One message's task, or `"all": true` for Stop everything. Exactly one of the two.
    TaskStop { message: Option<Id>, all: Option<bool> }
);
record!(
    /// Typed while the chat's task works (F12): it waits in memory and is read after the step
    /// that runs now. With `steer`, it replaces the text of that one while it still waits.
    TaskSteer { chat: Id, text: String, steer: Option<Id> }
);
record!(
    /// Deletes a steering message that hasn't been read.
    TaskUnsteer { steer: Id }
);
record!(
    /// Settings are text; the core checks each key and value.
    SettingsSet { key: String, value: String }
);
record!(
    /// The RAM card is shown (`true`) or hidden; while hidden the core stops reading memory (F4).
    MemoryWatch { on: bool }
);
record!(
    /// Activity log, newest first, older than `before` (seconds since 1970) if given.
    LogGet { before: Option<u64> }
);

macro_rules! asks {
    ($($name:literal => $variant:ident($body:ty)),* $(,)?) => {
        /// The asks Stage 1 uses.
        #[derive(Debug, Clone, PartialEq)]
        pub enum Ask { $($variant($body)),* }

        impl Ask {
            #[cfg_attr(not(test), allow(dead_code))] // the app writes asks; tests check both agree
            pub fn name(&self) -> &'static str {
                match self { $(Ask::$variant(_) => $name),* }
            }

            #[cfg_attr(not(test), allow(dead_code))]
            fn body(&self) -> Result<Value, serde_json::Error> {
                match self { $(Ask::$variant(b) => serde_json::to_value(b)),* }
            }

            /// None if the name isn't one of these asks.
            fn from_parts(name: &str, body: Value) -> Option<Result<Ask, serde_json::Error>> {
                match name {
                    $($name => Some(serde_json::from_value(body).map(Ask::$variant)),)*
                    _ => None,
                }
            }
        }

        #[cfg_attr(not(test), allow(dead_code))]
        pub const NOW: [&str; [$($name),*].len()] = [$($name),*];
    };
}

asks! {
    "chat.list" => ChatList(NoFields),
    "chat.create" => ChatCreate(ChatCreate),
    "chat.send" => ChatSend(ChatSend),
    "chat.open" => ChatOpen(ChatOpen),
    "chat.set" => ChatSet(ChatSet),
    "chat.delete" => ChatDelete(ChatRef),
    "chat.export" => ChatExport(ChatExport),
    "chat.summarise" => ChatSummarise(ChatRef),
    "chat.browse" => ChatBrowse(ChatBrowse),
    "install.check" => InstallCheck(InstallCheck),
    "task.stop" => TaskStop(TaskStop),
    "task.steer" => TaskSteer(TaskSteer),
    "task.unsteer" => TaskUnsteer(TaskUnsteer),
    "model.list" => ModelList(NoFields),
    "model.unload" => ModelUnload(NoFields),
    "model.fit" => ModelFit(ModelFit),
    "memory.watch" => MemoryWatch(MemoryWatch),
    "settings.get" => SettingsGet(NoFields),
    "settings.set" => SettingsSet(SettingsSet),
    "log.get" => LogGet(LogGet),
    "answer" => Answer(AnswerAsk),
    "data.delete" => DataDelete(NoFields),
    "data.get" => DataGet(NoFields),
    "log.clear" => LogClear(NoFields),
    "project.add" => ProjectAdd(ProjectAdd),
    "project.set" => ProjectSet(ProjectSet),
    "project.remove" => ProjectRemove(ProjectRef),
    "tests.answer" => TestsAnswer(TestsAnswer),
    "undo.preview" => UndoPreview(UndoPreview),
    "undo.apply" => UndoApply(UndoApply),
    "files.find" => FilesFind(FilesFind),
    "files.list" => FilesList(FilesList),
    "files.read" => FilesRead(FilesRead),
    "mission.get" => MissionGet(MissionGet),
    "mission.hide" => MissionHide(MissionHide),
    "project.check" => ProjectCheck(ProjectRef),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: Id,
    pub ask: Ask,
}

/// Why a line was refused. With an id, it's answered; without, it's an `error` event.
#[derive(Debug, Clone, PartialEq)]
pub struct Refusal {
    pub id: Option<Id>,
    pub code: &'static str,
    pub text: String,
}

fn refuse(id: Option<Id>, code: &'static str, text: impl Into<String>) -> Refusal {
    Refusal { id, code, text: text.into() }
}

/// Reads one ask line (without its newline).
pub fn decode(line: &[u8]) -> Result<Request, Refusal> {
    if line.len() > MAX_LINE {
        return Err(refuse(None, "too_big", "line over 1 MB"));
    }
    let mut map: Map<String, Value> =
        serde_json::from_slice(line).map_err(|e| refuse(None, "bad_json", format!("not a JSON object: {e}")))?;
    let Some(id) = map.remove("id").and_then(|v| v.as_u64()) else {
        return Err(refuse(None, "no_id", "\"id\" must be a whole number"));
    };
    let Some(Value::String(name)) = map.remove("ask") else {
        return Err(refuse(Some(id), "bad_fields", "\"ask\" must be text"));
    };
    let ask = match Ask::from_parts(&name, Value::Object(map)) {
        Some(Ok(ask)) => ask,
        Some(Err(e)) => return Err(refuse(Some(id), "bad_fields", e.to_string())),
        None => {
            return Err(refuse(Some(id), "unknown_ask", format!("no ask named {name:?}")));
        }
    };
    check(&ask).map_err(|t| refuse(Some(id), "bad_fields", t))?;
    Ok(Request { id, ask })
}

/// Rules serde can't state.
fn check(ask: &Ask) -> Result<(), String> {
    if let Ask::TaskStop(s) = ask
        && s.message.is_some() == (s.all == Some(true))
    {
        return Err("task.stop needs a message or \"all\": true, not both".into());
    }
    if let Ask::TaskSteer(s) = ask
        && s.text.trim().is_empty()
    {
        return Err("a steering message needs some text".into());
    }
    match ask {
        Ask::ChatSend(ChatSend { files: Some(f), .. }) | Ask::ChatCreate(ChatCreate { files: Some(f), .. }) => {
            attached(f)
        }
        _ => Ok(()),
    }
}

/// Attachments: at most 20, each a path with lines counted from 1, `to` never before `from`.
fn attached(files: &[Attach]) -> Result<(), String> {
    if files.len() > ATTACH_MOST {
        return Err(format!("at most {ATTACH_MOST} files go with one message"));
    }
    for a in files {
        match (a.from, a.to) {
            _ if a.path.trim().is_empty() => return Err("an attached file needs a path".into()),
            (Some(0), _) => return Err("lines are counted from 1".into()),
            (None, Some(_)) => return Err("\"to\" needs \"from\"".into()),
            (Some(f), Some(t)) if t < f => return Err(format!("{}: line {t} comes before {f}", a.path)),
            (Some(_), _) if a.text.is_some() => return Err("a file sent with its text has no lines to choose".into()),
            _ => {}
        }
    }
    Ok(())
}

/// Writes one ask line; the app does this, and tests check both sides agree.
#[cfg_attr(not(test), allow(dead_code))]
pub fn encode_request(r: &Request) -> Result<String, Refusal> {
    let mut map = match r.ask.body() {
        Ok(Value::Object(m)) => m,
        _ => return Err(refuse(Some(r.id), "bad_fields", "ask body isn't an object")),
    };
    map.insert("id".into(), r.id.into());
    map.insert("ask".into(), r.ask.name().into());
    line(&map)
}

/// Any message as one line, refused if over 1 MB. Compact JSON never holds a raw newline.
pub fn line<T: Serialize>(v: &T) -> Result<String, Refusal> {
    let s = serde_json::to_string(v).map_err(|e| refuse(None, "bad_json", e.to_string()))?;
    if s.len() > MAX_LINE {
        return Err(refuse(None, "too_big", "line over 1 MB"));
    }
    Ok(s)
}

/// The answer to a refused line, or the `error` event when there's no id to answer.
pub fn refusal_line(r: &Refusal) -> String {
    let problem = Problem { code: r.code.into(), text: r.text.clone() };
    let v = match r.id {
        Some(id) => serde_json::json!({ "id": id, "err": problem }),
        None => serde_json::to_value(Event::Error { code: problem.code, text: problem.text, chat: None })
            .unwrap_or(Value::Null),
    };
    v.to_string()
}

// ---- Answers ----

record!(Problem { code: String, text: String });
record!(ChatSummary {
    chat: Id,
    title: String,
    model: String,
    effort: Option<Effort>,
    state: State,
    updated: u64,
    project: Option<Id>,
    mode: ChatMode,
    browser: bool,
});
words!(
    /// A project's notes: none found, found but not approved, in use, or changed since you approved them.
    NotesState: Absent, Off, On, Changed
);
record!(
    /// A command you always allow in a project, and when it was last used.
    SavedRule { command: String, used: u64 }
);
record!(
    /// `env`: commands may read `.env` files. `env_left`: that was turned off, but you haven't
    /// confirmed that copies may remain (GUARDRAILS section 8).
    ProjectInfo {
        project: Id,
        name: String,
        path: String,
        missing: bool,
        env: bool,
        env_left: bool,
        notes: NotesState,
        secrets: Vec<String>,
        check: Option<String>,
        rules: Vec<SavedRule>,
    }
);
record!(NotesFile { file: String, text: String, tokens: u32, hash: String });
/// What a folder holds (GUARDRAILS section 7): at most 20 names in each list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    pub notes: Option<NotesFile>,
    pub control: Vec<String>,
    pub secrets: Vec<String>,
    pub links_out: Vec<String>,
    pub projects_inside: u32,
    pub looked: u32,
    pub stopped: bool,
    pub warning: Option<String>,
}
record!(Message {
    message: Id,
    role: Role,
    text: String,
    thinking: Option<String>,
    state: State,
    model: Option<String>,
    time: u64,
    evidence: Option<Evidence>,
    step: Option<StepInfo>,
    why: Option<String>,
});
record!(
    /// A saved step's tool and how it ended, so the app can mark it.
    StepInfo { tool: String, state: StepState }
);
record!(
    /// The app's own account of a finished task (GUARDRAILS section 16), from what it recorded,
    /// never from the model's words: files changed, commands run, and the line you see. `quotes`:
    /// those in its answer, if it browsed.
    Evidence { files: Vec<FileChange>, commands: Vec<RanCommand>, line: String, check: Option<CheckResult>, quotes: Option<Vec<Quote>>, tests: Option<TestsRun> }
);
words!(
    /// `Partly`: the last run passed, but an earlier run of other tests never did. `Unknown`: the
    /// command's exit code can't say.
    TestsEnd: Passed, Partly, Failed, Unknown
);
record!(
    /// The last tests the model ran itself, from their real exit code (GUARDRAILS section 16).
    /// `tests`: test and control files the task changed. `after`: files changed after the tests.
    /// `stale` and `files` as in a check.
    TestsRun { command: String, end: TestsEnd, why: String, tests: Vec<FileChange>, after: Vec<String>, stale: bool, files: String }
);
record!(
    /// `page`: the address of a page read in this chat that has these words; none if none does.
    /// `given`: the answer gives that address.
    Quote { text: String, page: Option<String>, given: bool }
);
words!(
    /// How the check command ended (ARCHITECTURE section 9): a timeout or a command that
    /// couldn't start is never "failed".
    CheckEnd: Passed, Failed, Timeout, NotRun, Stopped
);
record!(
    /// The last check of a task, from its real exit code. `why`: the exit code or what stopped
    /// it. `tests`: test and control files the task changed. `stale`: files changed since, so
    /// it no longer counts. `files`: a fingerprint of the project's files just after it ran.
    /// `kept`: you allowed the changed tests.
    CheckResult {
        command: String,
        end: CheckEnd,
        why: String,
        tries: u32,
        tests: Vec<String>,
        stale: bool,
        files: String,
        kept: Option<bool>,
    }
);
record!(
    /// `how`: created, edited, deleted, or "by a command"; more than one joined by ", then ".
    FileChange { path: String, how: String }
);
record!(RanCommand { command: String, end: String, ok: bool });
record!(
    /// How many test tasks a model passed, of how many it ran (evals/README.md).
    Checked { passed: u32, of: u32 }
);
record!(
    /// `name`: clean, the same for each build of one model; `build`: who made the file and how
    /// it's shrunk. `fits`: under the graphics chip's limit. `recommended`: the best checked model
    /// that fits. `load_ms`: how long it took to load last time.
    ModelInfo {
        model: String,
        name: String,
        build: String,
        engine: EngineKind,
        size: u64,
        context: u32,
        efforts: Vec<Effort>,
        loaded: bool,
        checked: Option<Checked>,
        fits: bool,
        recommended: bool,
        load_ms: Option<u64>,
    }
);
record!(LogEntry { time: u64, text: String });
record!(
    /// One part of the data folder and its size on disk (Settings, Data).
    Stored { part: String, bytes: u64 }
);

/// What `ok` holds, by ask. Asks with nothing to return answer `{}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum Reply {
    Chats {
        chats: Vec<ChatSummary>,
        projects: Vec<ProjectInfo>,
    },
    Project {
        project: Option<ProjectInfo>,
        look: Box<Look>,
    },
    Created {
        chat: Id,
        message: Id,
    },
    Sent {
        message: Id,
    },
    /// `tasks`: the model's task list for the chat, for the Tasks panel (F16).
    Messages {
        messages: Vec<Message>,
        more: bool,
        tasks: Vec<TaskItem>,
    },
    Models {
        models: Vec<ModelInfo>,
    },
    /// `fit`: "loads", "low" (under 3 GB to spare), "too_big" (Load Anyway may load it),
    /// "over_gpu" or "red" (it won't load). `why`: the numbers, when it doesn't load.
    Fit {
        fit: String,
        why: Option<String>,
    },
    Settings {
        settings: BTreeMap<String, String>,
    },
    Log {
        entries: Vec<LogEntry>,
        more: bool,
    },
    /// The data folder by part, and whether FileVault is on (None if macOS didn't say).
    Data {
        storage: Vec<Stored>,
        filevault: Option<bool>,
    },
    Undo {
        items: Vec<UndoItem>,
    },
    /// The undo's divider (undo to it to undo the undo), and the files left alone.
    Undone {
        divider: Id,
        restored: u32,
        skipped: Vec<String>,
    },
    /// A steering message waiting to be read, by its id in memory.
    Steered {
        steer: Id,
    },
    Found {
        files: Vec<Found>,
    },
    /// A folder's names, folders first; `more`: there were over 500.
    Listed {
        entries: Vec<Entry>,
        more: bool,
    },
    /// A file's text, for reading only.
    Opened {
        content: String,
        size: u64,
    },
    /// Check's facts, one per package, in the card's order.
    Checked {
        facts: Vec<PackageFacts>,
    },
    /// Mission Control's facts (F19): the core's at once, git's as last read; `mission` events
    /// bring git's as each project is read again.
    Mission {
        needs: Vec<MissionTask>,
        running: Vec<MissionTask>,
        failed: Vec<MissionTask>,
        done: Vec<MissionTask>,
        projects: Vec<MissionProject>,
        order: Vec<Attention>,
        heading: String,
    },
    /// Whether the chat may browse now (F22). If neo's tools changed, it's off: `changed` says
    /// how, and sending `accept` back accepts exactly that. `warning`: neo is open to the network.
    Browsing {
        on: bool,
        changed: Vec<String>,
        accept: Option<String>,
        warning: Option<String>,
    },
    /// Run tests ended in the project (F19).
    Tests {
        project: Id,
        tests: ProjectTests,
    },
    Done {},
}

/// Exactly one of `ok` and `err`; the other is left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ok: Option<Reply>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub err: Option<Problem>,
}

// ---- Events ----

words!(Part: Text, Thinking);
words!(StepState: Waiting, Running, Done, Failed, Blocked, Denied, Cancelled);
words!(ModelState: Loading, Ready, Unloading, Unloaded, Failed);
words!(Pressure: Normal, Warn, Critical);
record!(Tokens { read: u32, reused: u32, written: u32 });
record!(
    /// The context ring's parts (UI.md section 9), in tokens.
    ContextParts { app: u32, notes: u32, messages: u32, files: u32, output: u32 }
);

// An approval card, written by the core from the action, never the model's words: "Run make test",
// a diff, the red risk line, and whether "Always allow" is offered.
record!(
    /// An install card's own facts (F25), read again from the command the core built: the tool,
    /// its packages for Check, and the files it changes.
    InstallShown { tool: String, packages: Vec<InstallPackage>, files: Vec<String> }
);
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shows {
    pub what: String,
    pub detail: Option<String>,
    pub risk: Option<String>,
    pub always: bool,
    /// The site whose ordinary clicks may be allowed for this chat, if that's offered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<InstallShown>,
}

/// What the core tells the app. `files` comes in a later stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase", deny_unknown_fields)]
pub enum Event {
    Text {
        chat: Id,
        message: Id,
        part: Part,
        text: String,
    },
    Task {
        chat: Id,
        message: Id,
        state: State,
        why: Option<String>,
        tokens: Option<Tokens>,
        evidence: Option<Evidence>,
    },
    Model {
        model: String,
        state: ModelState,
        percent: Option<u8>,
    },
    Memory {
        pressure: Pressure,
        free: u64,
        swap: u64,
        engine: u64,
        swap_growing: bool,
    },
    Context {
        chat: Id,
        used: u32,
        limit: u32,
        estimated: bool,
        parts: ContextParts,
    },
    Error {
        code: String,
        text: String,
        chat: Option<Id>,
    },
    /// An approval waits; `ended` with the same id when it no longer does.
    Ask {
        chat: Id,
        message: Id,
        approval: String,
        kind: String,
        fingerprint: String,
        shows: Shows,
    },
    Ended {
        chat: Id,
        approval: String,
        why: String,
    },
    /// A steering message stopped waiting. `done`: the model read it, saved as `saved` after the
    /// step that ran; `stopped`: the task ended first, so it's saved as your message, not run.
    Steer {
        chat: Id,
        steer: Id,
        saved: Id,
        state: State,
    },
    /// One project's facts, read again for Mission Control, and the order and heading they make.
    Mission {
        project: Box<MissionProject>,
        order: Vec<Attention>,
        heading: String,
    },
    /// Run tests in a project is `waiting` for a task to stop changing it, or `running`.
    Testing {
        project: Id,
        state: String,
    },
    /// The model changed its task list: the whole list, in order (F16).
    Tasks {
        chat: Id,
        tasks: Vec<TaskItem>,
    },
    /// A tool call, as its row: "Read src/a.rs", its state, and a short result for you.
    Step {
        chat: Id,
        message: Id,
        step: Id,
        tool: String,
        what: String,
        state: StepState,
        result: Option<String>,
    },
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A small seeded random source (xorshift64*), so failures can be repeated.
    pub struct Rng(pub u64);

    impl Rng {
        pub fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
        }

        pub fn below(&mut self, n: u64) -> u64 {
            self.next() % n.max(1)
        }
    }

    const SAMPLES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../samples/messages.json"));
    const MAP: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/backend/0-MAP.md"));

    fn samples(part: &str) -> Vec<Value> {
        let all: Value = serde_json::from_str(SAMPLES).unwrap();
        all[part].as_array().unwrap().clone()
    }

    fn line_of(sample: &Value) -> Vec<u8> {
        match &sample["raw"] {
            Value::String(raw) => raw.as_bytes().to_vec(),
            _ => sample["line"].to_string().into_bytes(),
        }
    }

    /// The same value with `null` fields left out, since both mean none.
    pub fn no_nulls(v: Value) -> Value {
        match v {
            Value::Object(m) => {
                Value::Object(m.into_iter().filter(|(_, x)| !x.is_null()).map(|(k, x)| (k, no_nulls(x))).collect())
            }
            Value::Array(a) => Value::Array(a.into_iter().map(no_nulls).collect()),
            x => x,
        }
    }

    fn code(r: &Result<Request, Refusal>) -> &str {
        match r {
            Ok(_) => "ok",
            Err(f) => f.code,
        }
    }

    #[test]
    fn sample_asks_decode_as_expected_and_encode_back_the_same() {
        let asks = samples("asks");
        assert!(asks.len() >= 40);
        for s in &asks {
            let got = decode(&line_of(s));
            assert_eq!(code(&got), s["expect"], "{s}");
            match got {
                Ok(req) => {
                    let back: Value = serde_json::from_str(&encode_request(&req).unwrap()).unwrap();
                    assert_eq!(no_nulls(back), s["line"], "encoded back differently");
                }
                Err(f) => {
                    let answer: Value = serde_json::from_str(&refusal_line(&f)).unwrap();
                    assert_eq!(answer["id"].as_u64(), f.id, "{s}");
                    let code = if f.id.is_some() { &answer["err"]["code"] } else { &answer["code"] };
                    assert_eq!(code, f.code);
                }
            }
        }
    }

    #[test]
    fn every_stage_1_ask_has_a_working_sample() {
        let ok: Vec<String> = samples("asks")
            .iter()
            .filter(|s| s["expect"] == "ok")
            .map(|s| s["line"]["ask"].as_str().unwrap().to_string())
            .collect();
        for name in NOW {
            assert!(ok.iter().any(|n| n == name), "no sample for {name}");
        }
    }

    #[test]
    fn the_36_asks_are_the_maps_36() {
        let table = MAP.split("**36 messages from the app to the core.**").nth(1).unwrap();
        let table = table.split("**Buttons that reuse").next().unwrap();
        let mut in_map: Vec<&str> = table
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|w| w.chars().all(|c| c.is_ascii_lowercase() || c == '.') && !w.starts_with('.'))
            .collect();
        in_map.sort();
        in_map.dedup();
        let mut ours: Vec<&str> = NOW.to_vec();
        ours.sort();
        assert_eq!(ours.len(), 36, "an ask is listed twice");
        assert_eq!(in_map, ours);
    }

    #[test]
    fn sample_answers_and_events_read_and_write_back_the_same() {
        let shape = |r: &Reply| match r {
            Reply::Chats { .. } => "chat.list",
            Reply::Project { .. } => "project.add",
            Reply::Created { .. } => "chat.create",
            Reply::Sent { .. } => "chat.send",
            Reply::Messages { .. } => "chat.open",
            Reply::Models { .. } => "model.list",
            Reply::Fit { .. } => "model.fit",
            Reply::Settings { .. } => "settings.get",
            Reply::Log { .. } => "log.get",
            Reply::Data { .. } => "data.get",
            Reply::Done {} => "chat.delete",
            Reply::Undo { .. } => "undo.preview",
            Reply::Undone { .. } => "undo.apply",
            Reply::Steered { .. } => "task.steer",
            Reply::Found { .. } => "files.find",
            Reply::Listed { .. } => "files.list",
            Reply::Opened { .. } => "files.read",
            Reply::Checked { .. } => "install.check",
            Reply::Mission { .. } => "mission.get",
            Reply::Tests { .. } => "project.check",
            Reply::Browsing { .. } => "chat.browse",
        };
        for s in samples("answers") {
            let a: Answer = serde_json::from_value(s["line"].clone()).unwrap();
            assert_eq!(no_nulls(serde_json::to_value(&a).unwrap()), s["line"]);
            assert!(a.ok.is_some() != a.err.is_some());
            if let Some(r) = &a.ok {
                assert_eq!(shape(r), s["for"], "{s}");
            }
        }
        let mut kinds = Vec::new();
        for s in samples("events") {
            let e: Event = serde_json::from_value(s["line"].clone()).unwrap();
            assert_eq!(no_nulls(serde_json::to_value(&e).unwrap()), s["line"]);
            kinds.push(s["line"]["event"].as_str().unwrap().to_string());
        }
        for k in ["text", "task", "model", "memory", "context", "error", "steer", "mission"] {
            assert!(kinds.iter().any(|x| x == k), "no sample event {k}");
        }
    }

    fn send_of_len(len: usize) -> Vec<u8> {
        let empty = br#"{"id":1,"ask":"chat.send","chat":1,"text":""}"#;
        let mut line = empty[..empty.len() - 2].to_vec();
        line.extend(vec![b'a'; len - empty.len()]);
        line.extend(br#""}"#);
        assert_eq!(line.len(), len);
        line
    }

    #[test]
    fn size_limit_is_exact_both_ways() {
        assert_eq!(code(&decode(&send_of_len(MAX_LINE))), "ok");
        assert_eq!(code(&decode(&send_of_len(MAX_LINE + 1))), "too_big");
        let ask = |n| Request {
            id: 1,
            ask: Ask::ChatSend(ChatSend { chat: 1, text: "a".repeat(n), files: None, anyway: None }),
        };
        // The text length that makes the line exactly MAX_LINE.
        let fits = MAX_LINE - br#"{"id":1,"ask":"chat.send","chat":1,"text":"","files":null,"anyway":null}"#.len();
        assert_eq!(encode_request(&ask(fits)).unwrap().len(), MAX_LINE);
        assert_eq!(encode_request(&ask(fits + 1)).unwrap_err().code, "too_big");
    }

    #[test]
    fn lines_never_hold_a_raw_newline() {
        let e = Event::Text { chat: 1, message: 2, part: Part::Text, text: "a\nb\r\n\u{2028}c".into() };
        assert!(!line(&e).unwrap().contains('\n'));
    }

    #[test]
    fn random_bytes_are_refused_without_a_crash() {
        let mut rng = Rng(0xdec0_de01);
        for _ in 0..20_000 {
            let len = rng.below(64) as usize;
            let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
            assert!(decode(&bytes).is_err() || bytes.starts_with(b"{"));
        }
    }

    #[test]
    fn changed_samples_never_crash_and_what_passes_survives_a_round_trip() {
        let mut rng = Rng(0x0bad_cafe);
        let lines: Vec<Vec<u8>> = samples("asks").iter().map(line_of).collect();
        let alphabet = br#"{}[]":,0123456789-.eE truefalsnul\idaskchat"#;
        let (mut passed, mut refused) = (0, 0);
        for _ in 0..50_000 {
            let mut l = lines[rng.below(lines.len() as u64) as usize].clone();
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(l.len() as u64 + 1) as usize;
                let b = alphabet[rng.below(alphabet.len() as u64) as usize];
                match rng.below(3) {
                    0 if at < l.len() => l[at] = b,
                    1 if at < l.len() => drop(l.remove(at)),
                    _ => l.insert(at, b),
                }
            }
            match decode(&l) {
                Ok(req) => {
                    passed += 1;
                    let again = decode(encode_request(&req).unwrap().as_bytes()).unwrap();
                    assert_eq!(again, req);
                }
                Err(f) => {
                    refused += 1;
                    assert!(["too_big", "bad_json", "no_id", "bad_fields", "unknown_ask"].contains(&f.code));
                }
            }
        }
        assert!(passed > 100 && refused > 10_000, "{passed} passed, {refused} refused");
    }
}

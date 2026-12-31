import Foundation

// The messages between the app and the core: one JSON object per line, at most 1 MB.
// The same as core/src/proto.rs; both are tested against samples/messages.json.
// The app writes asks and reads answers and events. A missing field and `null` both mean none.

enum Proto {
    /// Longest line either side may send, not counting the newline.
    static let maxLine = 1 << 20

    static let encoder: JSONEncoder = {
        let e = JSONEncoder()
        e.keyEncodingStrategy = .convertToSnakeCase
        e.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return e
    }()

    static let decoder: JSONDecoder = {
        let d = JSONDecoder()
        d.keyDecodingStrategy = .convertFromSnakeCase
        return d
    }()
}

enum Effort: String, Codable, Sendable { case low, medium, high, off, on }
/// A message's state. The message is the task.
enum TaskState: String, Codable, Sendable { case queued, loading, working, waiting, done, stopped, failed, interrupted }
/// `steer`: a steering message of yours the model read (F12), not a task of its own.
enum Role: String, Codable, Sendable { case user, assistant, tool, divider, steer, check, summary }
enum EngineKind: String, Codable, Sendable { case llama, ollama }
enum Part: String, Codable, Sendable { case text, thinking }
enum StepState: String, Codable, Sendable { case waiting, running, done, failed, blocked, denied, cancelled }
enum ModelState: String, Codable, Sendable { case loading, ready, unloading, unloaded, failed }
enum Pressure: String, Codable, Sendable { case normal, warn, critical }
/// The three modes (GUARDRAILS section 6); only your click sends one.
enum ChatMode: String, Codable, Sendable {
    case manual, plan
    case acceptEdits = "accept_edits"
}
/// Your answer to an approval. A plan card's are manual or acceptEdits (approve, and go on in
/// that mode) or deny (keep planning).
enum Choice: String, Codable, Sendable {
    case allow, always, deny, manual, site
    case acceptEdits = "accept_edits"
}

// MARK: Asks

/// The asks so far. The others in the backend map come in later stages.
enum Ask: Equatable, Sendable {
    case chatList
    /// `anyway`: Load Anyway, chosen as you picked the model; also on `chatSet`, with a model.
    case chatCreate(
        text: String, model: String? = nil, effort: Effort? = nil, project: UInt64? = nil, mode: ChatMode? = nil,
        files: [Attach]? = nil, anyway: Bool = false)
    /// `files`: what you attached with `@` or by dropping (F15), in a project's chat only.
    /// `anyway`: Load Anyway was pressed, so this task loads the chat's model though it doesn't fit.
    case chatSend(chat: UInt64, text: String, files: [Attach]? = nil, anyway: Bool = false)
    /// The `@` picker: names in the project holding `text`'s letters in order.
    case filesFind(project: UInt64, text: String)
    /// The Files panel: a folder's names ("." is the top), and one file's text.
    case filesList(project: UInt64, path: String, chat: UInt64? = nil)
    case filesRead(project: UInt64, path: String)
    case chatOpen(chat: UInt64, before: UInt64? = nil)
    case chatSet(
        chat: UInt64, title: String? = nil, model: String? = nil, effort: Effort? = nil, mode: ChatMode? = nil,
        project: UInt64? = nil, anyway: Bool = false)
    /// Whether a model would load now, asked as you pick it.
    case modelFit(model: String)
    case chatDelete(chat: UInt64)
    case chatExport(chat: UInt64, path: String)
    case chatSummarise(chat: UInt64)
    /// Browser on or off (F22); `accept` is the fingerprint of neo's changed tools you were shown.
    case chatBrowse(chat: UInt64, on: Bool, accept: String? = nil)
    /// Check on an install card (F25).
    case installCheck(tool: String, packages: [InstallPackage])
    /// Mission Control's facts (F19); `mission` events follow as git is read again, unless `saved`.
    case missionGet(saved: Bool = false)
    /// Hides one thing by its key: a notes item until `until`, or a finished task. Never an approval.
    case missionHide(key: String, until: UInt64? = nil)
    /// Run tests (F19): answered when the check ends; `testing` events say what it waits for.
    case projectCheck(project: UInt64)
    case taskStop(message: UInt64)
    case taskStopAll
    /// Typed while the task works (F12); with `steer`, a new text for one still waiting.
    case taskSteer(chat: UInt64, text: String, steer: UInt64? = nil)
    case taskUnsteer(steer: UInt64)
    case modelList
    case modelUnload
    case memoryWatch(on: Bool)
    case settingsGet
    case settingsSet(key: String, value: String)
    case logGet(before: UInt64? = nil)
    case logClear
    case dataDelete
    case dataGet
    case answer(approval: String, fingerprint: String, say: Choice)
    /// A folder you chose: looked at, or saved with `save`; `notes` approves the notes you saw.
    case projectAdd(path: String, save: Bool? = nil, notes: String? = nil, again: UInt64? = nil)
    /// Rename, or approve notes ("" turns them off). With neither, the core looks again.
    case projectSet(
        project: UInt64, name: String? = nil, notes: String? = nil, secrets: [String]? = nil, check: String? = nil)
    /// The `.env` switch, the warning after turning it off, and removing an "always allow"
    /// command (GUARDRAILS sections 8 and 11): `project.set` too, each on its own.
    case projectEnv(project: UInt64, on: Bool)
    case projectEnvConfirm(project: UInt64)
    case projectForget(project: UInt64, command: String)
    case projectRemove(project: UInt64)
    /// Allow (`keep`) or Deny for tests the latest task changed; Deny puts them back and checks again.
    case testsAnswer(message: UInt64, keep: Bool)
    /// "Undo to here" on one of your messages, or on an undo's divider to undo the undo.
    case undoPreview(message: UInt64)
    /// `take`: files you edited since that you chose to restore anyway.
    case undoApply(message: UInt64, take: [String])

    var name: String {
        switch self {
        case .chatList: "chat.list"
        case .chatCreate: "chat.create"
        case .chatSend: "chat.send"
        case .filesFind: "files.find"
        case .filesList: "files.list"
        case .filesRead: "files.read"
        case .chatOpen: "chat.open"
        case .chatSet: "chat.set"
        case .chatDelete: "chat.delete"
        case .chatExport: "chat.export"
        case .chatSummarise: "chat.summarise"
        case .chatBrowse: "chat.browse"
        case .installCheck: "install.check"
        case .missionGet: "mission.get"
        case .missionHide: "mission.hide"
        case .projectCheck: "project.check"
        case .taskStop, .taskStopAll: "task.stop"
        case .taskSteer: "task.steer"
        case .taskUnsteer: "task.unsteer"
        case .modelList: "model.list"
        case .modelUnload: "model.unload"
        case .modelFit: "model.fit"
        case .memoryWatch: "memory.watch"
        case .settingsGet: "settings.get"
        case .settingsSet: "settings.set"
        case .logGet: "log.get"
        case .logClear: "log.clear"
        case .dataDelete: "data.delete"
        case .dataGet: "data.get"
        case .answer: "answer"
        case .projectAdd: "project.add"
        case .projectSet, .projectEnv, .projectEnvConfirm, .projectForget: "project.set"
        case .projectRemove: "project.remove"
        case .testsAnswer: "tests.answer"
        case .undoPreview: "undo.preview"
        case .undoApply: "undo.apply"
        }
    }
}

struct Request: Encodable, Equatable, Sendable {
    let id: UInt64
    let ask: Ask

    func encode(to encoder: Encoder) throws {
        var c = encoder.container(keyedBy: Key.self)
        try c.encode(id, forKey: "id")
        try c.encode(ask.name, forKey: "ask")
        switch ask {
        case .chatList, .modelList, .modelUnload, .settingsGet, .dataDelete, .dataGet, .logClear:
            break
        case .missionGet(let saved):
            if saved { try c.encode(true, forKey: "saved") }
        case .chatCreate(let text, let model, let effort, let project, let mode, let files, let anyway):
            try c.encode(text, forKey: "text")
            try c.encodeIfPresent(model, forKey: "model")
            try c.encodeIfPresent(effort, forKey: "effort")
            try c.encodeIfPresent(project, forKey: "project")
            try c.encodeIfPresent(mode, forKey: "mode")
            try c.encodeIfPresent(files, forKey: "files")
            if anyway { try c.encode(true, forKey: "anyway") }
        case .modelFit(let model):
            try c.encode(model, forKey: "model")
        case .chatSend(let chat, let text, let files, let anyway):
            try c.encode(chat, forKey: "chat")
            try c.encode(text, forKey: "text")
            try c.encodeIfPresent(files, forKey: "files")
            if anyway { try c.encode(true, forKey: "anyway") }
        case .filesFind(let project, let text):
            try c.encode(project, forKey: "project")
            try c.encode(text, forKey: "text")
        case .filesList(let project, let path, let chat):
            try c.encode(project, forKey: "project")
            try c.encode(path, forKey: "path")
            try c.encodeIfPresent(chat, forKey: "chat")
        case .filesRead(let project, let path):
            try c.encode(project, forKey: "project")
            try c.encode(path, forKey: "path")
        case .chatOpen(let chat, let before):
            try c.encode(chat, forKey: "chat")
            try c.encodeIfPresent(before, forKey: "before")
        case .chatSet(let chat, let title, let model, let effort, let mode, let project, let anyway):
            try c.encode(chat, forKey: "chat")
            try c.encodeIfPresent(title, forKey: "title")
            try c.encodeIfPresent(model, forKey: "model")
            try c.encodeIfPresent(effort, forKey: "effort")
            try c.encodeIfPresent(mode, forKey: "mode")
            try c.encodeIfPresent(project, forKey: "project")
            if anyway { try c.encode(true, forKey: "anyway") }
        case .chatDelete(let chat), .chatSummarise(let chat):
            try c.encode(chat, forKey: "chat")
        case .chatBrowse(let chat, let on, let accept):
            try c.encode(chat, forKey: "chat")
            try c.encode(on, forKey: "on")
            try c.encodeIfPresent(accept, forKey: "accept")
        case .installCheck(let tool, let packages):
            try c.encode(tool, forKey: "tool")
            try c.encode(packages, forKey: "packages")
        case .chatExport(let chat, let path):
            try c.encode(chat, forKey: "chat")
            try c.encode(path, forKey: "path")
        case .taskStop(let message):
            try c.encode(message, forKey: "message")
        case .taskStopAll:
            try c.encode(true, forKey: "all")
        case .taskSteer(let chat, let text, let steer):
            try c.encode(chat, forKey: "chat")
            try c.encode(text, forKey: "text")
            try c.encodeIfPresent(steer, forKey: "steer")
        case .taskUnsteer(let steer):
            try c.encode(steer, forKey: "steer")
        case .settingsSet(let key, let value):
            try c.encode(key, forKey: "key")
            try c.encode(value, forKey: "value")
        case .logGet(let before):
            try c.encodeIfPresent(before, forKey: "before")
        case .memoryWatch(let on):
            try c.encode(on, forKey: "on")
        case .answer(let approval, let fingerprint, let say):
            try c.encode(approval, forKey: "approval")
            try c.encode(fingerprint, forKey: "fingerprint")
            try c.encode(say, forKey: "say")
        case .projectAdd(let path, let save, let notes, let again):
            try c.encode(path, forKey: "path")
            try c.encodeIfPresent(save, forKey: "save")
            try c.encodeIfPresent(notes, forKey: "notes")
            try c.encodeIfPresent(again, forKey: "again")
        case .projectSet(let project, let name, let notes, let secrets, let check):
            try c.encode(project, forKey: "project")
            try c.encodeIfPresent(check, forKey: "check")
            try c.encodeIfPresent(name, forKey: "name")
            try c.encodeIfPresent(notes, forKey: "notes")
            try c.encodeIfPresent(secrets, forKey: "secrets")
        case .projectEnv(let project, let on):
            try c.encode(project, forKey: "project")
            try c.encode(on, forKey: "env")
        case .projectEnvConfirm(let project):
            try c.encode(project, forKey: "project")
            try c.encode(true, forKey: "env_confirm")
        case .projectForget(let project, let command):
            try c.encode(project, forKey: "project")
            try c.encode(command, forKey: "forget")
        case .testsAnswer(let message, let keep):
            try c.encode(message, forKey: "message")
            try c.encode(keep, forKey: "keep")
        case .projectRemove(let project), .projectCheck(let project):
            try c.encode(project, forKey: "project")
        case .missionHide(let key, let until):
            try c.encode(key, forKey: "key")
            try c.encodeIfPresent(until, forKey: "until")
        case .undoPreview(let message):
            try c.encode(message, forKey: "message")
        case .undoApply(let message, let take):
            try c.encode(message, forKey: "message")
            try c.encode(take, forKey: "take")
        }
    }

    /// One line, without its newline. Nil if it would be over 1 MB.
    func line() throws -> Data? {
        let data = try Proto.encoder.encode(self)
        return data.count <= Proto.maxLine ? data : nil
    }
}

/// Any JSON key, for writing asks field by field.
struct Key: CodingKey, ExpressibleByStringLiteral {
    let stringValue: String
    var intValue: Int? { nil }
    init(stringValue: String) { self.stringValue = stringValue }
    init?(intValue: Int) { nil }
    init(stringLiteral value: String) { stringValue = value }
}

// MARK: Answers

struct Problem: Codable, Equatable, Sendable {
    let code: String
    let text: String
}

struct ChatSummary: Codable, Equatable, Sendable {
    let chat: UInt64
    let title: String
    let model: String
    let effort: Effort?
    let state: TaskState
    let updated: UInt64
    var project: UInt64? = nil
    /// The chat's mode; only a chat in a project has one that matters.
    var mode: ChatMode? = nil
    /// Browsing is on (F22).
    var browser = false
}

/// A project's notes: none found, not approved, in use, or changed since you approved them.
enum NotesState: String, Codable, Sendable { case absent, off, on, changed }

/// A file or folder you attached, by its path in the project; `from` and `to` are the lines of
/// `@cart.py:20-60`, counted from 1. A folder gives only its names. In Recents, `path` is the
/// file's name.
struct Attach: Codable, Hashable, Sendable {
    let path: String
    var from: UInt32? = nil
    var to: UInt32? = nil
    /// In Recents: the file's text, read by the app from the file you chose (F6).
    var text: String? = nil
}

/// One answer in the `@` picker. `size` is in bytes; `secret` files ask before they're read.
/// One package at one exact version, on an install card.
struct InstallPackage: Codable, Equatable, Sendable {
    let name: String
    let version: String
}

/// Check's audit of one package. A fact that's nil is "Unknown", never "safe".
struct PackageFacts: Codable, Equatable, Sendable {
    let name: String
    let version: String
    var ageDays: Int64? = nil
    var licence: String? = nil
    var problems: [String]? = nil
    var script: Bool? = nil
    let warnings: [String]
}

/// A task in Mission Control: a chat's latest task, or with `approval`, the approval waiting in it.
struct MissionTask: Codable, Equatable, Sendable {
    let chat, message: UInt64
    let title: String
    var project: UInt64? = nil
    let state: String
    let at: UInt64
    var approval: UInt64? = nil
    /// "2 files · check passed", from the app's record, never the model's words.
    var did: String? = nil
}

/// A project's git facts. `git`: "yes", "none", "failed" or "unread"; `read`: when.
struct MissionProject: Codable, Equatable, Sendable {
    let id: UInt64
    let name: String
    let git: String
    var branch: String? = nil
    var commit: String? = nil
    var committed: UInt64? = nil
    var uncommitted: UInt32? = nil
    var unpushed: UInt32? = nil
    var why: String? = nil
    var read: UInt64? = nil
    var notes: MissionNotes? = nil
    /// When uncommitted or unpushed work was first seen; `warning`: the one shown, if any.
    var dirty: UInt64? = nil
    var warning: String? = nil
    var tests: ProjectTests? = nil
    var quiet: Bool? = nil
    var next: NextStep? = nil
}

/// A project's next step. `from`: "tasks" (the model's list), "notes" (yours) or "model" (its
/// "Next:" line, F20); `source` says where in words.
struct NextStep: Codable, Equatable, Sendable {
    let text, from, source: String

    /// A step the model wrote says so wherever it shows (GUARDRAILS section 16).
    var label: String { from == "notes" ? text : "\(text) · model's note" }
}

/// The last Run tests in a project; `result.stale`: files changed since.
struct ProjectTests: Codable, Equatable, Sendable {
    let result: Evidence.Check
    let output: String
    let at: UInt64
}

struct TestsDone: Codable, Equatable, Sendable {
    let project: UInt64
    let tests: ProjectTests
}

/// One thing in the order of importance, most important first. `rank`: 1 approval, 2 failed,
/// 3 your notes, 4 not seen, 5 left for 3 days; `kind` names it.
struct Attention: Codable, Equatable, Sendable {
    /// What `missionHide` takes.
    let key: String
    let rank: UInt8
    let kind, title: String
    var project: UInt64? = nil
    var chat: UInt64? = nil
    var message: UInt64? = nil
    var approval: UInt64? = nil
    var at: UInt64? = nil
    var source: String? = nil
    var date: String? = nil
}

/// What a project's notes say: files read, the first open item, items waiting on you, conflicts.
struct MissionNotes: Codable, Equatable, Sendable {
    let files: [NoteSource]
    let open: UInt32
    var next: NoteItem? = nil
    let waiting: [NoteItem]
    let conflicts: [String]
}

struct NoteSource: Codable, Equatable, Sendable {
    let file: String
    let changed: UInt64
}

/// An item from the notes and where it is; `date`: the one written in it, `YYYY-MM-DD`.
struct NoteItem: Codable, Equatable, Sendable {
    let text, file: String
    let line: UInt32
    var date: String? = nil
}

struct MissionFacts: Codable, Equatable, Sendable {
    var needs, running, failed, done: [MissionTask]
    var projects: [MissionProject]
    var order: [Attention]
    var heading: String
}

/// Run tests is `waiting` for a task to stop changing the project, or `running`.
struct TestingEvent: Codable, Equatable, Sendable {
    let project: UInt64
    let state: String
}

struct MissionEvent: Codable, Equatable, Sendable {
    let project: MissionProject
    let order: [Attention]
    let heading: String
}

struct Found: Codable, Equatable, Sendable {
    let path: String
    let folder, secret: Bool
    let size: UInt64
}

/// One name in a folder of the Files panel. `change`: "edited" or "created" by this chat.
struct Entry: Codable, Equatable, Sendable {
    let name: String
    let folder, secret, ignored: Bool
    var change: String? = nil
}

/// A command you always allow in a project, and when it was last used.
struct SavedRule: Codable, Equatable, Sendable {
    let command: String
    let used: UInt64
}

struct ProjectInfo: Codable, Equatable, Sendable {
    let project: UInt64
    let name, path: String
    /// The folder at its path isn't the one you added: moved, renamed or replaced.
    let missing, env: Bool
    let notes: NotesState
    /// Secret names you added (GUARDRAILS section 8).
    var secrets: [String] = []
    /// The check command you set (ARCHITECTURE section 9), run after a task's edits.
    var check: String? = nil
    /// The `.env` switch was turned off, but you haven't confirmed that copies may remain.
    var envLeft = false
    var rules: [SavedRule] = []
}

struct NotesFile: Codable, Equatable, Sendable {
    let file, text: String
    let tokens: UInt32
    let hash: String
}

/// What a folder holds (GUARDRAILS section 7): at most 20 names in each list.
struct FolderLook: Codable, Equatable, Sendable {
    let notes: NotesFile?
    let control, secrets, linksOut: [String]
    let projectsInside, looked: UInt32
    let stopped: Bool
    let warning: String?
}

struct Message: Codable, Equatable, Sendable {
    let message: UInt64
    let role: Role
    let text: String
    let thinking: String?
    let state: TaskState
    let model: String?
    let time: UInt64
    /// On your message once its task has ended in a project: the app's own account of it.
    var evidence: Evidence? = nil
    /// On a step: its tool and how it ended.
    var step: StepInfo? = nil
    /// On your message: why its task failed, was stopped by a limit or was cut off.
    var why: String? = nil
}

/// A saved step's tool and how it ended, for its icon and mark.
struct StepInfo: Codable, Equatable, Sendable {
    let tool: String
    let state: StepState
}

/// What a finished task changed and ran, from the core's records, never the model's words
/// (GUARDRAILS section 16). `line` is what you see.
struct Evidence: Codable, Equatable, Sendable {
    struct FileChange: Codable, Equatable, Sendable {
        let path, how: String
    }
    struct RanCommand: Codable, Equatable, Sendable {
        let command, end: String
        let ok: Bool
    }
    /// The task's last check, from its real exit code (F14). `tests`: test and control files
    /// the task changed. `stale`: files changed since it ran.
    struct Check: Codable, Equatable, Sendable {
        enum End: String, Codable, Sendable {
            case passed, failed, timeout
            case notRun = "not_run"
            case stopped
        }
        let command: String
        let end: End
        let why: String
        let tries: UInt32
        let tests: [String]
        let stale: Bool
        let files: String
        /// You allowed the changed tests.
        var kept: Bool? = nil
    }
    /// A quote in the answer: `page` is a page read in this chat that has its words, if any
    /// does; `given`, whether the answer gives that address.
    struct Quote: Codable, Equatable, Sendable {
        let text: String
        var page: String? = nil
        let given: Bool
    }
    /// The last tests the model ran itself, from their exit code. `tests`: test and control files
    /// the task changed. `after`: files changed after the tests. `stale`: changed since the task.
    struct Tests: Codable, Equatable, Sendable {
        enum End: String, Codable, Sendable { case passed, partly, failed, unknown }
        let command: String
        let end: End
        let why: String
        let tests: [FileChange]
        let after: [String]
        let stale: Bool
        let files: String
    }
    let files: [FileChange]
    let commands: [RanCommand]
    let line: String
    var check: Check? = nil
    /// Only if it ran tests and the project has no check result.
    var tests: Tests? = nil
    /// Only if it browsed.
    var quotes: [Quote]? = nil
}

/// How many test tasks a model passed, of how many it ran.
struct Checked: Codable, Equatable, Sendable {
    let passed: UInt32
    let of: UInt32
    /// 2 in 3 or better: ready to use.
    var ready: Bool { of > 0 && passed * 3 >= of * 2 }
}

/// `name` is the same for each build of one model; `build` says whose file and how it's shrunk.
struct ModelInfo: Codable, Equatable, Sendable {
    let model: String
    let name: String
    let build: String
    let engine: EngineKind
    let size: UInt64
    let context: UInt32
    let efforts: [Effort]
    let loaded: Bool
    let checked: Checked?
    let fits: Bool
    let recommended: Bool
    /// How long it took to load last time, in thousandths of a second.
    var loadMs: UInt64? = nil
}

enum UndoChange: String, Codable, Sendable { case restore, remove, recreate }

/// One file undo would change. `conflict`: you edited it since. `gone`: its copy is past 24 hours.
struct UndoItem: Codable, Equatable, Sendable, Identifiable {
    let path: String
    let change: UndoChange
    let conflict: Bool
    let gone: Bool
    var id: String { path }
}

struct LogEntry: Codable, Equatable, Sendable {
    let time: UInt64
    let text: String
}

/// One part of the data folder and the space it takes (Settings, Data).
struct Stored: Codable, Equatable, Sendable {
    let part: String
    let bytes: UInt64
}

/// The data folder by part, and whether FileVault is on (nil if macOS didn't say).
struct DataFacts: Codable, Equatable, Sendable {
    let storage: [Stored]
    let filevault: Bool?
}

/// Whether a chat may browse now (F22). If neo's tools changed, it's off: `changed` says how, and
/// `accept` is what to send back to accept exactly that.
struct Browsing: Codable, Equatable, Sendable {
    let on: Bool
    let changed: [String]
    let accept: String?
    let warning: String?
}

/// Whether a model would load now: "loads", "low", "too_big" (Load Anyway may load it),
/// "over_gpu" or "red" (it won't). `why`: the numbers, when it doesn't load.
struct ModelFit: Codable, Equatable, Sendable {
    let fit: String
    let why: String?

    var fits: Bool { fit == "loads" || fit == "low" }
}

/// What `ok` holds, by the ask it answers.
enum Reply: Equatable, Sendable {
    case chats([ChatSummary], projects: [ProjectInfo] = [])
    case project(ProjectInfo?, look: FolderLook)
    case created(chat: UInt64, message: UInt64)
    case sent(message: UInt64)
    /// A chat's messages, and the model's task list for it.
    case messages([Message], more: Bool, tasks: [TaskItem] = [])
    case models([ModelInfo])
    case fit(ModelFit)
    case settings([String: String])
    case log([LogEntry], more: Bool)
    case data(DataFacts)
    case undo([UndoItem])
    /// The undo's divider (undo to it to undo the undo), and the files left alone.
    case undone(divider: UInt64, restored: UInt32, skipped: [String])
    /// A steering message waiting to be read, by its id.
    case steered(steer: UInt64)
    case found([Found])
    case listed([Entry], more: Bool)
    case opened(content: String, size: UInt64)
    case checked([PackageFacts])
    case browsing(Browsing)
    case tests(TestsDone)
    case mission(MissionFacts)
    case done
}

/// A line from the core: an answer to an ask, or an event.
enum Incoming: Equatable, Sendable {
    case answer(id: UInt64, result: Result<Reply, Problem>)
    case event(Event)
}

extension Problem: Error {}

extension Incoming {
    private struct Head: Decodable {
        let id: UInt64?
        let err: Problem?
    }

    private struct Ok<Body: Decodable>: Decodable { let ok: Body }

    /// Reads one line. `asked` gives the ask each pending id was for.
    static func read(_ line: Data, asked: (UInt64) -> Ask?) throws -> Incoming {
        let head = try Proto.decoder.decode(Head.self, from: line)
        guard let id = head.id else {
            return .event(try Proto.decoder.decode(Event.self, from: line))
        }
        if let err = head.err {
            return .answer(id: id, result: .failure(err))
        }
        guard let ask = asked(id) else {
            throw DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "answer to unknown id \(id)"))
        }
        return .answer(id: id, result: .success(try reply(line, for: ask)))
    }

    private static func ok<T: Decodable>(_ line: Data, _ type: T.Type) throws -> T {
        try Proto.decoder.decode(Ok<T>.self, from: line).ok
    }

    private struct Chats: Decodable {
        let chats: [ChatSummary]
        let projects: [ProjectInfo]
    }
    private struct Project: Decodable {
        let project: ProjectInfo?
        let look: FolderLook
    }
    private struct Created: Decodable { let chat, message: UInt64 }
    private struct Sent: Decodable { let message: UInt64 }
    private struct Messages: Decodable {
        let messages: [Message]
        let more: Bool
        let tasks: [TaskItem]
    }
    private struct Models: Decodable { let models: [ModelInfo] }
    private struct Settings: Decodable { let settings: [String: String] }
    private struct Log: Decodable {
        let entries: [LogEntry]
        let more: Bool
    }
    private struct Undo: Decodable { let items: [UndoItem] }
    private struct Undone: Decodable {
        let divider: UInt64
        let restored: UInt32
        let skipped: [String]
    }
    private struct Steered: Decodable { let steer: UInt64 }
    private struct FoundFiles: Decodable { let files: [Found] }
    private struct Listed: Decodable {
        let entries: [Entry]
        let more: Bool
    }
    private struct Opened: Decodable {
        let content: String
        let size: UInt64
    }
    private struct Checked: Decodable { let facts: [PackageFacts] }
    private struct Nothing: Decodable {}

    static func reply(_ line: Data, for ask: Ask) throws -> Reply {
        switch ask {
        case .chatList:
            let c = try ok(line, Chats.self)
            return .chats(c.chats, projects: c.projects)
        case .projectAdd, .projectSet, .projectEnv, .projectEnvConfirm, .projectForget:
            let p = try ok(line, Project.self)
            return .project(p.project, look: p.look)
        case .chatCreate:
            let c = try ok(line, Created.self)
            return .created(chat: c.chat, message: c.message)
        case .chatSend: return .sent(message: try ok(line, Sent.self).message)
        case .chatOpen:
            let m = try ok(line, Messages.self)
            return .messages(m.messages, more: m.more, tasks: m.tasks)
        case .modelList: return .models(try ok(line, Models.self).models)
        case .modelFit: return .fit(try ok(line, ModelFit.self))
        case .settingsGet: return .settings(try ok(line, Settings.self).settings)
        case .logGet:
            let l = try ok(line, Log.self)
            return .log(l.entries, more: l.more)
        case .dataGet: return .data(try ok(line, DataFacts.self))
        case .undoPreview: return .undo(try ok(line, Undo.self).items)
        case .undoApply:
            let u = try ok(line, Undone.self)
            return .undone(divider: u.divider, restored: u.restored, skipped: u.skipped)
        case .taskSteer: return .steered(steer: try ok(line, Steered.self).steer)
        case .filesFind: return .found(try ok(line, FoundFiles.self).files)
        case .filesList:
            let l = try ok(line, Listed.self)
            return .listed(l.entries, more: l.more)
        case .filesRead:
            let o = try ok(line, Opened.self)
            return .opened(content: o.content, size: o.size)
        case .chatBrowse: return .browsing(try ok(line, Browsing.self))
        case .installCheck: return .checked(try ok(line, Checked.self).facts)
        case .missionGet: return .mission(try ok(line, MissionFacts.self))
        case .projectCheck: return .tests(try ok(line, TestsDone.self))
        case .chatSet, .chatDelete, .chatExport, .taskStop, .taskStopAll, .modelUnload, .memoryWatch, .settingsSet,
            .dataDelete, .logClear, .answer, .projectRemove, .taskUnsteer, .chatSummarise, .missionHide,
            .testsAnswer:
            _ = try ok(line, Nothing.self)
            return .done
        }
    }
}

// MARK: Events

struct Tokens: Codable, Equatable, Sendable {
    let read, reused, written: UInt32
}

/// The context ring's parts (UI.md section 9), in tokens.
struct ContextParts: Codable, Equatable, Sendable {
    let app, notes, messages, files, output: UInt32
}

struct TextEvent: Codable, Equatable, Sendable {
    let chat, message: UInt64
    let part: Part
    let text: String
}

struct TaskEvent: Codable, Equatable, Sendable {
    let chat, message: UInt64
    let state: TaskState
    let why: String?
    let tokens: Tokens?
    var evidence: Evidence? = nil
}

struct ModelEvent: Codable, Equatable, Sendable {
    let model: String
    let state: ModelState
    let percent: UInt8?
}

struct MemoryEvent: Codable, Equatable, Sendable {
    let pressure: Pressure
    let free, swap, engine: UInt64
    let swapGrowing: Bool
}

struct ContextEvent: Codable, Equatable, Sendable {
    let chat: UInt64
    let used, limit: UInt32
    let estimated: Bool
    let parts: ContextParts
}

struct ErrorEvent: Codable, Equatable, Sendable {
    let code, text: String
    let chat: UInt64?
}

/// An approval card, written by the core from the action itself.
struct Shows: Codable, Equatable, Sendable {
    let what: String
    let detail, risk: String?
    let always: Bool
    /// The site whose ordinary clicks may be allowed for this chat, if that's offered.
    var site: String? = nil
    /// On an install card only: the tool, packages and files, as the core built them.
    var install: InstallShown? = nil
}

/// An install card's own facts (F25), for Check and the Changes line.
struct InstallShown: Codable, Equatable, Sendable {
    let tool: String
    let packages: [InstallPackage]
    let files: [String]
}

struct AskEvent: Codable, Equatable, Sendable {
    let chat, message: UInt64
    let approval, kind, fingerprint: String
    let shows: Shows
}

struct EndedEvent: Codable, Equatable, Sendable {
    let chat: UInt64
    let approval, why: String
}

/// A tool call, as one row: "Read src/a.rs", its state, and a short result.
struct StepEvent: Codable, Equatable, Sendable {
    let chat, message, step: UInt64
    let tool, what: String
    let state: StepState
    let result: String?
}

/// One step in the model's task list (F16). Only the model changes it.
struct TaskItem: Codable, Equatable, Sendable {
    let text: String
    let done: Bool
}

/// The model's whole task list for a chat, sent each time it changes.
struct TasksEvent: Codable, Equatable, Sendable {
    let chat: UInt64
    let tasks: [TaskItem]
}

/// A steering message stopped waiting: `done`, read and saved as `saved`; `stopped`, the task
/// ended first, so it's saved as your message and not run.
struct SteerEvent: Codable, Equatable, Sendable {
    let chat, steer, saved: UInt64
    let state: TaskState
}

/// What the core tells the app. An event this app doesn't know is kept by name and not shown.
enum Event: Decodable, Equatable, Sendable {
    case text(TextEvent)
    case task(TaskEvent)
    case model(ModelEvent)
    case memory(MemoryEvent)
    case context(ContextEvent)
    case error(ErrorEvent)
    case ask(AskEvent)
    case ended(EndedEvent)
    case step(StepEvent)
    case steer(SteerEvent)
    case tasks(TasksEvent)
    case mission(MissionEvent)
    case testing(TestingEvent)
    case unknown(String)

    init(from decoder: Decoder) throws {
        let kind = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: "event")
        switch kind {
        case "text": self = .text(try TextEvent(from: decoder))
        case "task": self = .task(try TaskEvent(from: decoder))
        case "model": self = .model(try ModelEvent(from: decoder))
        case "memory": self = .memory(try MemoryEvent(from: decoder))
        case "context": self = .context(try ContextEvent(from: decoder))
        case "error": self = .error(try ErrorEvent(from: decoder))
        case "ask": self = .ask(try AskEvent(from: decoder))
        case "ended": self = .ended(try EndedEvent(from: decoder))
        case "step": self = .step(try StepEvent(from: decoder))
        case "steer": self = .steer(try SteerEvent(from: decoder))
        case "tasks": self = .tasks(try TasksEvent(from: decoder))
        case "mission": self = .mission(try MissionEvent(from: decoder))
        case "testing": self = .testing(try TestingEvent(from: decoder))
        default: self = .unknown(kind)
        }
    }
}

// MARK: Lines

/// Splits what the core writes into lines, holding at most `Proto.maxLine` bytes of one line.
struct LineReader {
    enum Line: Equatable {
        case whole(Data)
        /// Over 1 MB: thrown away up to the next newline.
        case tooBig
    }

    private var buffer = Data()
    private var tooBig = false

    mutating func push(_ chunk: Data) -> [Line] {
        var lines: [Line] = []
        var rest = chunk[...]
        while !rest.isEmpty {
            let newline = rest.firstIndex(of: 10)
            let part = rest[rest.startIndex..<(newline ?? rest.endIndex)]
            if !tooBig && buffer.count + part.count > Proto.maxLine {
                tooBig = true
                buffer = Data()
            }
            if !tooBig { buffer.append(part) }
            guard let newline else { break }
            lines.append(tooBig ? .tooBig : .whole(buffer))
            buffer = Data()
            tooBig = false
            rest = rest[(newline + 1)...]
        }
        return lines
    }

    /// The pipe closed: a last line with no newline still counts.
    mutating func finish() -> [Line] {
        defer { (buffer, tooBig) = (Data(), false) }
        if tooBig { return [.tooBig] }
        return buffer.isEmpty ? [] : [.whole(buffer)]
    }
}

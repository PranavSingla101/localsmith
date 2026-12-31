import Foundation
import Observation

/// Something that can send asks to the core: CoreLink, or a fake in tests.
protocol Asking: AnyObject {
    func ask(_ ask: Ask, done: @escaping CoreLink.Done)
}

extension CoreLink: Asking {}

/// What the screens show, kept up to date from answers and events (ARCHITECTURE section 14).
/// Answers and events arrive on the main queue.
@MainActor
@Observable
final class AppModel {
    enum Screen: Hashable {
        case new
        case chat(UInt64)
        case mission
    }

    /// A reply as it streams in, keyed by the task (your message) it answers.
    struct Live: Equatable {
        var text = ""
        var thinking = ""
        /// Tool calls so far, in order; a step's later event replaces its row.
        var steps: [StepEvent] = []
        /// Steering messages the model read, each after the steps shown when it was.
        var read: [Read] = []
    }

    /// A steering message read during a task, placed after `after` steps.
    struct Read: Equatable {
        let id: UInt64
        let text: String
        let after: Int
    }

    /// A steering message waiting for the end of the step (F12), by its id in the core.
    struct Steer: Equatable {
        let id: UInt64
        var text: String
    }

    private(set) var chats: [ChatSummary] = []
    /// Your projects, oldest first; the project New starts in (nil is No project); and a folder
    /// being added, or a project's notes being looked at, shown in a sheet (Projects.swift).
    var projects: [ProjectInfo] = []
    var newProject: UInt64?
    /// The mode New starts in: Manual unless you choose another (GUARDRAILS section 6).
    var newMode: ChatMode = .manual
    var adding: Adding?
    /// "Undo to here" being looked at before anything changes (Undo.swift).
    var undoing: Undoing?
    var screen: Screen = .new
    /// Each chat's messages, oldest first. Only opened chats are kept.
    private(set) var messages: [UInt64: [Message]] = [:]
    private(set) var more: [UInt64: Bool] = [:]
    private(set) var live: [UInt64: Live] = [:]
    /// Each chat's steering messages not yet read, and the one being edited in the box.
    private(set) var steers: [UInt64: [Steer]] = [:]
    private(set) var editing: [UInt64: UInt64] = [:]
    /// Each screen keeps its own unsent text (UI.md section 7).
    var drafts: [Screen: String] = [:]
    /// What each screen's message will carry, shown as tags above the box (F15); the `@`
    /// picker's answers; and a big file waiting for "part or all" (Mention.swift).
    var attached: [Screen: [Attach]] = [:]
    /// Each chat's task list from the model, and the chats whose Tasks panel is open, or that
    /// you closed so it stays closed (Tasks.swift).
    var tasks: [UInt64: [TaskItem]] = [:]
    var tasksOpen: Set<UInt64> = []
    var tasksClosed: Set<UInt64> = []
    /// Chats you asked to summarise, until their next task ends; and offers you closed (F18).
    var summariseAsked: Set<UInt64> = []
    var summaryDeclined: Set<UInt64> = []
    /// Chats whose Files panel is open, and each project's tree, tabs and texts (Files.swift).
    var filesOpen: Set<UInt64> = []
    var browsers: [UInt64: Browser] = [:]
    var found: [Found] = []
    var choosing: Found?
    var problem: String?
    /// The chat whose task failed, while its problem shows in the bar.
    var problemChat: UInt64?
    /// Update… was pressed on the engine notice; asks before the new version is trusted.
    var confirmingEngine = false
    /// Mission Control's facts, once asked for; each project's Run tests while it waits or runs;
    /// and whether a `mission.get` is out, with another wanted after it (Mission.swift).
    var mission: MissionFacts? {
        didSet { badge(needsYou) }  // the Dock's number is the page's
    }
    var testing: [UInt64: String] = [:]
    /// When the page last asked for git to be read.
    var missionRead = Date.distantPast
    var missionAsking = false
    var missionAgain = false
    /// Projects shown as last saved, until git and the notes are read again.
    var missionChecking: Set<UInt64> = []
    /// The Settings tab shown, and how to open the Settings window (set by the app).
    var settingsTab: SettingsTab = .general
    var showSettings: (() -> Void)?
    var showPage: @MainActor (URL) -> Bool = PageOpener.show
    /// Why the last secret-name change was refused, shown in Settings' Safety tab.
    var secretsProblem: String?
    /// The core's refusal of a tool folder, in its own words.
    var toolsProblem: String?
    /// Not now was pressed on the offer to add Node; it's made again when the app next opens.
    var nodeDeclined = false
    var status = "Starting…"
    /// neo's changed tools waiting for you, and each chat's network warning (Browsing.swift).
    var neoChanged: NeoChanged?
    var browserWarnings: [UInt64: String] = [:]
    /// The models this Mac has, and the core's settings, for the model menu.
    var models: [ModelInfo] = []
    var settings: [String: String] = [:]
    /// The model and effort chosen on New before sending; nil means the defaults.
    var newModel: String?
    var newEffort: Effort?
    /// Load Anyway, chosen as you picked New's model.
    var newAnyway = false
    /// A model you picked that won't fit now, waiting for Load Anyway or Cancel.
    var notFitting: (model: String, fit: ModelFit)?
    /// Whether the model in use fits now, when that was last asked, and the chats whose next
    /// message loads theirs anyway (LoadState.swift).
    var room: Room?
    var roomAsked = Date.distantPast
    var anywayChats: Set<UInt64> = []
    /// The latest memory reading, and each chat's latest context use.
    private(set) var memory: MemoryEvent?
    /// Whether the core was last told to read memory; it starts on. Whether the window can be
    /// seen, and whether the core is running to be told.
    var memoryWatched = true
    var windowVisible = true
    /// The main window is closed while the app runs on (Closing.swift).
    var closed = false
    var coreRunning = false
    /// Whether the core has run since the app opened, and the asks waiting for its first start.
    var coreRan = false
    var starting: [(Ask, (@MainActor (Problem) -> Void)?, @MainActor (Reply) -> Void)] = []
    private(set) var context: [UInt64: ContextEvent] = [:]
    /// The approval waiting in each chat, at most one; and the clock, which tests set.
    private(set) var approvals: [UInt64: Approval] = [:]
    var now: () -> Date = Date.init
    /// The activity log shown in Settings, newest first, and whether older lines remain.
    var log: [LogEntry] = []
    var logMore = false
    /// Storage by part and FileVault, for Settings, Data.
    var dataFacts: DataFacts?
    /// `⌥⌘M` opens the model list; `⌘\` hides the sidebar.
    var pickingModel = false
    var sidebarShown = true
    /// The message box should take the keyboard: at launch, and when a screen opens other than by
    /// a sidebar click. The box clears it once it has.
    var wantsBox = true
    /// Letters typed in the sidebar, for the message box to put after its text.
    var typedAhead = ""

    /// A printable key pressed in the sidebar: it goes to the message box, if this screen has one.
    func typeIntoBox(_ keys: String) -> Bool {
        guard screen != .mission, !keys.isEmpty,
            keys.unicodeScalars.allSatisfy({ !CharacterSet.controlCharacters.contains($0) })
        else {
            return false
        }
        typedAhead += keys
        wantsBox = true
        return true
    }

    /// Projects open in the sidebar (Projects.swift).
    var openProjects = AppModel.savedOpen()

    /// The window's zoom (Zoom.swift), 1 at actual size.
    var zoom = Zoom.saved()
    /// Tells VoiceOver something once, such as a reply that ended (UI.md section 17).
    var announce: @MainActor (String) -> Void = { _ in }
    /// Notifications and the Dock badge (Alerts.swift), set by the app: whether Localsmith is in
    /// front, whether you want them, showing one, taking back a chat's, and the badge's number.
    var inFront: @MainActor () -> Bool = { true }
    var alertsOn: @MainActor () -> Bool = { true }
    var notify: @MainActor (Alert) -> Void = { _ in }
    var withdraw: @MainActor (UInt64) -> Void = { _ in }
    var badge: @MainActor (Int) -> Void = { _ in }

    private weak var link: Asking?
    /// Whether an ask can reach the core now, or will once it first starts.
    var canAsk: Bool { link != nil && (coreRunning || !coreRan) }

    /// A model made with its link is ready to ask (tests); the app attaches the link later and
    /// asks wait in `starting` until the core runs.
    init(link: Asking?) {
        self.link = link
        coreRunning = link != nil
    }

    func attach(_ link: Asking) {
        self.link = link
    }

    // MARK: Asks

    func refresh() {
        ask(.chatList) { [weak self] r in
            guard case .chats(let list, let projects) = r else { return }
            self?.chats = list.sorted { $0.updated > $1.updated }
            self?.projects = projects
            if self?.room?.model != self?.current.model { self?.checkRoom() }
        }
    }

    /// Shows a screen. Picked in the sidebar, the keyboard stays there; otherwise the message box
    /// takes it.
    func open(_ screen: Screen, fromSidebar: Bool = false) {
        closed = false
        (self.screen, notFitting) = (screen, nil)  // a memory warning belongs to the screen it was asked on
        wantsBox = !fromSidebar
        if screen == .mission { loadMission() }  // read again each time it's opened
        checkRoom()
        guard case .chat(let chat) = screen else { return }
        if problemChat == chat { clearProblem() }  // it's under the message there
        withdraw(chat)  // you're looking at it now
        newProject = chats.first { $0.chat == chat }?.project  // New starts in the project you were in
        if let p = newProject, !openProjects.contains(p) { setOpen(p, true) }  // so its row shows picked
        ask(.chatOpen(chat: chat)) { [weak self] r in
            guard case .messages(let list, let more, let tasks) = r else { return }
            self?.messages[chat] = list.reversed()
            self?.more[chat] = more
            self?.showTasks(tasks, in: chat)
        }
    }

    /// Sends the draft of the current screen: a new chat from New, a message in a chat.
    func send() {
        let place = screen
        let text = (drafts[place] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        if case .chat(let chat) = place, undoTyped(text, in: chat) { return }  // Undo.swift
        drafts[place] = nil
        let files = attached.removeValue(forKey: place).flatMap { $0.isEmpty ? nil : $0 }
        (found, choosing) = ([], nil)
        let back: @MainActor (Problem) -> Void = { [weak self] p in  // refused: your text and files stay
            guard let self else { return }
            problem = p.text
            drafts[place] = text
            attached[place] = files
        }
        switch place {
        case .mission:
            return  // no message box on Mission Control
        case .new:
            let mode = newProject == nil || newMode == .manual ? nil : newMode
            let new = Ask.chatCreate(
                text: text, model: newModel, effort: newEffort, project: newProject, mode: mode, files: files,
                anyway: newAnyway)
            ask(new, failed: back) { [weak self] r in
                guard case .created(let chat, _) = r else { return }
                self?.newModel = nil
                self?.newEffort = nil
                self?.newAnyway = false
                self?.newMode = .manual
                self?.refresh()
                self?.open(.chat(chat))
            }
        case .chat(let chat) where approvals[chat] == nil && activeTask(in: chat) != nil:
            drafts[place] = text  // kept until the core takes it
            attached[place] = files  // and what you attached, for the message after the task
            steer(text, in: chat)
        case .chat(let chat):
            approvals[chat] = nil  // the core denies it: a message never counts as approval
            ask(.chatSend(chat: chat, text: text, files: files), failed: back) { [weak self] r in
                if case .sent = r { self?.sent(in: chat) }
            }
        }
    }

    /// The state a chat's sidebar mark shows. A chat with an approval waiting needs you, though its
    /// task counts as working for the first minute, until it lets another go first (31 Dec).
    func mark(_ c: ChatSummary) -> TaskState { approvals[c.chat] == nil ? c.state : .waiting }

    /// Your click or key on a chat's approval panel. Nothing is sent until the panel's rules
    /// allow it; then the card goes and the core gets one answer.
    func answer(_ choice: Choice, in chat: UInt64) {
        guard let card = approvals[chat], let said = card.click(choice, at: now()) else { return }
        approvals[chat] = nil
        ask(.answer(approval: card.ask.approval, fingerprint: card.ask.fingerprint, say: said)) { _ in }
        // Approving a plan moves the chat out of Plan mode: show it now, not at the task's end.
        let mode: ChatMode? = said == .manual ? .manual : said == .acceptEdits ? .acceptEdits : nil
        if let mode, let i = chats.firstIndex(where: { $0.chat == chat }) { chats[i].mode = mode }
    }

    /// A key on the panel: Return and Escape deny (Approval.key).
    func press(_ key: Approval.Key, in chat: UInt64) {
        guard let card = approvals[chat], let said = card.key(key, at: now()) else { return }
        answer(said, in: chat)
    }

    /// Check's answer, kept only if the same card is still waiting.
    func setAudit(_ audit: Approval.Audit, approval: String, in chat: UInt64) {
        guard approvals[chat]?.ask.approval == approval else { return }
        approvals[chat]?.audit = audit
    }

    /// The long text was scrolled to its end.
    func readToEnd(in chat: UInt64) {
        approvals[chat]?.readToEnd = true
    }

    /// Continue: an ordinary message you can see (Backend map section 7). `anyway`: Load
    /// Anyway, so the model loads though it doesn't fit.
    func resume(_ chat: UInt64, anyway: Bool = false) {
        ask(.chatSend(chat: chat, text: "Continue", anyway: anyway)) { [weak self] r in
            if case .sent = r { self?.sent(in: chat) }
        }
    }

    /// The core has your message. Load Anyway was for this one only.
    private func sent(in chat: UInt64) {
        anywayChats.remove(chat)
        refresh()
        open(.chat(chat))
    }

    /// Typing while the task works steers it: "Will be read after this step" (UI.md section 7).
    private func steer(_ text: String, in chat: UInt64) {
        let edit = editing[chat]
        ask(.taskSteer(chat: chat, text: text, steer: edit)) { [weak self] r in
            guard let self, case .steered(let id) = r else { return }
            drafts[.chat(chat)] = nil
            editing[chat] = nil
            var list = steers[chat] ?? []
            if let i = list.firstIndex(where: { $0.id == id }) {
                list[i].text = text
            } else {
                list.append(Steer(id: id, text: text))
            }
            steers[chat] = list
        }
    }

    /// Edit puts a waiting steering message back in the box; sending replaces it.
    func editSteer(_ id: UInt64, in chat: UInt64) {
        guard let s = steers[chat]?.first(where: { $0.id == id }) else { return }
        editing[chat] = id
        drafts[.chat(chat)] = s.text
    }

    func deleteSteer(_ id: UInt64, in chat: UInt64) {
        ask(.taskUnsteer(steer: id)) { [weak self] _ in
            self?.steers[chat]?.removeAll { $0.id == id }
            if self?.editing[chat] == id { self?.editing[chat] = nil }
        }
    }

    func stop(message: UInt64) {
        ask(.taskStop(message: message)) { _ in }
    }

    /// The task running or waiting in a chat: its latest message of yours that hasn't ended.
    func activeTask(in chat: UInt64) -> UInt64? {
        guard let last = messages[chat]?.last(where: { $0.role == .user }) else { return nil }
        return [.queued, .loading, .working, .waiting].contains(last.state) ? last.message : nil
    }

    // MARK: Events

    func apply(_ event: Event) {
        switch event {
        case .text(let t):
            var l = live[t.message] ?? Live()
            if t.part == .text { l.text += t.text } else { l.thinking += t.text }
            live[t.message] = l
        case .task(let t):
            setState(t.message, in: t.chat, t.state, why: t.why)
            if [.done, .stopped, .failed, .interrupted].contains(t.state) {
                // An open chat says why under your message, with its fix; the bar is for the others.
                if let why = t.why, [.failed, .stopped].contains(t.state), screen != .chat(t.chat) {
                    (problem, problemChat) = (why, t.chat)  // a limit says why
                }
                announce(ending(t))
                alert(.failure(t, project: projectName(of: t.chat)))
                summariseAsked.remove(t.chat)
                refresh()
                reload(t.chat, clearing: t.message)
            } else {
                refresh()
            }
            missionChanged()
        case .error(let e):
            problem = e.text
        case .model(let e) where [.ready, .unloaded, .failed].contains(e.state):
            loadModels()  // so the menu says which is loaded
        case .memory(let m):
            memory = m
            memoryChanged()
        case .context(let c):
            context[c.chat] = c
        case .ask(let a):
            approvals[a.chat] = Approval(a, shown: now())
            announce("Approval needed in \(chats.first { $0.chat == a.chat }?.title ?? "a chat"): \(a.shows.what)")
            alert(.approval(a, project: projectName(of: a.chat)))
            missionChanged()
        case .ended(let e) where approvals[e.chat]?.ask.approval == e.approval:
            approvals[e.chat] = nil
            withdraw(e.chat)  // nothing left to answer
            missionChanged()
        case .step(let s):
            var l = live[s.message] ?? Live()
            if let i = l.steps.firstIndex(where: { $0.step == s.step }) { l.steps[i] = s } else { l.steps.append(s) }
            live[s.message] = l
        case .tasks(let t):
            showTasks(t.tasks, in: t.chat)
        case .steer(let e):
            let text = steers[e.chat]?.first { $0.id == e.steer }?.text
            steers[e.chat]?.removeAll { $0.id == e.steer }
            if editing[e.chat] == e.steer { editing[e.chat] = nil }  // too late to edit: sent anew
            if e.state == .done, let text, let task = activeTask(in: e.chat) {
                var l = live[task] ?? Live()
                l.read.append(Read(id: e.saved, text: text, after: l.steps.count))
                live[task] = l
            }
        case .mission(let e):
            applyMission(e)
        case .testing(let e):
            testing[e.project] = e.state
        case .model, .ended, .unknown:
            break
        }
    }

    /// What VoiceOver says when a reply ends: streaming text isn't read word by word.
    private func ending(_ t: TaskEvent) -> String {
        let title = chats.first { $0.chat == t.chat }?.title ?? "a chat"
        switch t.state {
        case .done: return "Reply finished in \(title)"
        case .stopped: return "Stopped in \(title)"
        case .failed: return "Failed in \(title): \(t.why ?? "no reason given")"
        default: return "Interrupted in \(title)"
        }
    }

    /// Deletes one chat; the core leaves none of its text behind (F23).
    func deleteChat(_ chat: UInt64) {
        ask(.chatDelete(chat: chat)) { [weak self] _ in
            guard let self else { return }
            (messages[chat], more[chat], context[chat], drafts[.chat(chat)]) = (nil, nil, nil, nil)
            withdraw(chat)
            if screen == .chat(chat) { screen = .new }
            refresh()
        }
    }

    /// After deleting everything: nothing is kept on screen either.
    func forgetAll() {
        for c in chats { withdraw(c.chat) }
        (chats, messages, more, live, context, drafts, log) = ([], [:], [:], [:], [:], [:], [])
        (attached, found, choosing) = ([:], [], nil)
        (projects, newProject, adding) = ([], nil, nil)
        (mission, missionChecking) = (nil, [])
        screen = .new
    }

    func clearProblem() {
        (problem, problemChat) = (nil, nil)
    }

    // MARK: Helpers

    private func setState(_ message: UInt64, in chat: UInt64, _ state: TaskState, why: String?) {
        guard var list = messages[chat], let i = list.firstIndex(where: { $0.message == message }) else { return }
        let m = list[i]
        list[i] = Message(
            message: m.message, role: m.role, text: m.text, thinking: m.thinking, state: state, model: m.model,
            time: m.time, why: why)
        messages[chat] = list
    }

    /// Reads the saved chat again once a reply ends; the streamed copy is dropped after.
    /// A chat not in front is forgotten instead, and read when next opened: reading it counts
    /// as seeing it in Mission Control.
    func reload(_ chat: UInt64, clearing message: UInt64) {
        guard messages[chat] != nil, screen == .chat(chat), !closed else {
            (messages[chat], more[chat], live[message]) = (nil, nil, nil)
            return
        }
        ask(.chatOpen(chat: chat)) { [weak self] r in
            guard case .messages(let list, let more, let tasks) = r else { return }
            self?.messages[chat] = list.reversed()
            self?.more[chat] = more
            self?.live[message] = nil
            self?.showTasks(tasks, in: chat)
        }
    }

    /// Asks made while the core is first starting, such as the model menu's list, are held and
    /// sent once it runs; asking then put up "The core isn't running" (7 Dec).
    /// `failed`, if given, takes a refusal instead of the window-wide problem line.
    func ask(
        _ a: Ask, failed: (@MainActor (Problem) -> Void)? = nil, then: @escaping @MainActor (Reply) -> Void
    ) {
        if !coreRunning, !coreRan, starting.count < 100 {
            starting.append((a, failed, then))
            return
        }
        guard let link, coreRunning else {
            problem = "The core isn't running."
            return
        }
        link.ask(a) { result in
            MainActor.assumeIsolated {
                switch result {
                case .success(let reply): then(reply)
                case .failure(let p):
                    if let failed { failed(p) } else { self.problem = p.text }
                }
            }
        }
    }
}

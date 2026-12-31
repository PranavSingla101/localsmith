import Foundation

/// A folder being added, or a project's notes being looked at again: what the core found,
/// shown in a sheet before anything is saved (F7; GUARDRAILS section 7).
struct Adding: Equatable, Identifiable {
    let path: String
    let look: FolderLook
    /// Choosing the folder again for this missing project.
    var again: UInt64?
    /// Looking at this project's notes, rather than adding a folder.
    var project: UInt64?

    var id: String { path }
    var name: String { (path as NSString).lastPathComponent }
    /// Notes can be used only when found and at most 2,000 tokens (GUARDRAILS section 12).
    var notesUsable: Bool { (look.notes?.tokens ?? .max) <= 2_000 }
}

/// Projects: add, choose again, notes, rename, remove, and the chats in each (F7).
extension AppModel {
    /// A chat's place in the sidebar: its project, or Recents (nil).
    func chats(in project: UInt64?) -> [ChatSummary] {
        chats.filter { $0.project == project }
    }

    func project(_ id: UInt64?) -> ProjectInfo? {
        projects.first { $0.project == id }
    }

    /// The folder you chose in the Mac's folder window is looked at first; nothing is saved.
    /// Choosing a project's folder again says which project, so its own path isn't "already added".
    func lookAt(_ path: String, again: UInt64? = nil) {
        ask(.projectAdd(path: path, again: again)) { [weak self] r in
            guard case .project(_, let look) = r else { return }
            self?.adding = Adding(path: path, look: look, again: again)
        }
    }

    /// A folder dropped on New or the sidebar is looked at first too; one already added opens in
    /// New. False if no folder was dropped.
    @discardableResult
    func dropFolder(_ urls: [URL]) -> Bool {
        let folders = urls.filter(Mention.isFolder)
        guard let folder = folders.first else { return false }
        guard folders.count == 1 else {
            problem = "Drop one project's folder at a time."
            return false
        }
        // Projects are saved by their real path, so a link to one is still that project.
        let path = (try? folder.resourceValues(forKeys: [.canonicalPathKey]).canonicalPath) ?? folder.path
        if let p = projects.first(where: { $0.path == path && !$0.missing }) {
            newChat(in: p.project)
        } else {
            lookAt(path)
        }
        return true
    }

    /// Add: saved, with its notes only if you chose to use the ones you were shown.
    func confirmAdd(useNotes: Bool) {
        guard let a = adding, a.project == nil else { return }
        let notes = useNotes && a.notesUsable ? a.look.notes?.hash : nil
        ask(.projectAdd(path: a.path, save: true, notes: notes, again: a.again)) { [weak self] r in
            guard let self, case .project(let info, _) = r else { return }
            adding = nil
            if let info { newChat(in: info.project) }
            refresh()
        }
    }

    /// Shows the project's notes as they are now, before you turn them on.
    func reviewNotes(_ project: UInt64) {
        ask(.projectSet(project: project)) { [weak self] r in
            guard case .project(let info?, let look) = r else { return }
            self?.adding = Adding(path: info.path, look: look, project: project)
        }
    }

    /// Uses the notes you were shown, by their fingerprint, or turns them off.
    func setNotes(_ project: UInt64, use: Bool) {
        let hash = use ? adding.flatMap { $0.project == project && $0.notesUsable ? $0.look.notes?.hash : nil } : ""
        guard let hash else { return }
        ask(.projectSet(project: project, notes: hash)) { [weak self] _ in
            if self?.adding?.project == project { self?.adding = nil }
            self?.refresh()
        }
    }

    func renameProject(_ project: UInt64, to name: String) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty else { return }
        ask(.projectSet(project: project, name: name)) { [weak self] _ in self?.refresh() }
    }

    /// The check command, exactly as you typed it; empty turns it off (F14).
    func setCheck(_ project: UInt64, to command: String) {
        ask(.projectSet(project: project, check: command.trimmingCharacters(in: .whitespacesAndNewlines))) {
            [weak self] _ in self?.refresh()
        }
    }

    /// What removing says first (UI.md section 3).
    func removeWarning(_ project: UInt64) -> String {
        let name = self.project(project)?.name ?? "this project"
        let n = chats(in: project).count
        let moved =
            n == 0 ? "It has no chats." : "Its \(n) chat\(n == 1 ? "" : "s") move\(n == 1 ? "s" : "") to Recents."
        return "This removes \(name) from Localsmith. The folder and its files stay where they are. \(moved)"
    }

    func removeProject(_ project: UInt64) {
        ask(.projectRemove(project: project)) { [weak self] _ in
            if self?.newProject == project { self?.newProject = nil }
            self?.refresh()
        }
    }

    /// `+` on a project: New, in that project. Nothing is saved until you send.
    func newChat(in project: UInt64?) {
        screen = .new
        newProject = project
        newMode = .manual
        checkRoom()
    }

    /// A problem you fix in Settings gets a button there: no llama-server chosen yet (a new
    /// install's first message says only that).
    /// Shown when the engine folder you chose was updated (the core's `engine_newer`). Localsmith runs
    /// its own copy of the version you trusted, so nothing stops; Update is offered, never taken.
    static let engineNotice = "Unsloth updated its engine. Localsmith keeps using the version you trusted."

    func noticeEngine() {
        if settings["engine_newer"]?.isEmpty == false, problem == nil { problem = Self.engineNotice }
    }

    /// Update, after you confirm: trusts and copies the folder as it is now.
    func updateEngine() {
        clearProblem()
        if let p = settings["engine_program"], !p.isEmpty { set("engine_program", p) }
    }

    var engineUpdateText: String {
        let folder = URL(fileURLWithPath: settings["engine_program"] ?? "").deletingLastPathComponent().path
        let print = (settings["engine_newer"] ?? "").prefix(12)
        return "Localsmith will trust the files now in \(folder) (fingerprint \(print)) and keep its own copy. "
            + "Choose Update only if you updated Unsloth yourself."
    }

    /// Dismiss; on the engine notice that's Not now, so this version isn't offered again.
    func dismissProblem() {
        if problem == Self.engineNotice, let v = settings["engine_newer"], !v.isEmpty { set("engine_skipped", v) }
        clearProblem()
    }

    func problemAction() -> String? {
        if problem == Self.engineNotice { return "Update…" }
        if problemChat != nil, problem?.hasPrefix("it doesn't fit") == true { return "Load Anyway" }
        return problem?.contains("llama-server") == true ? "Choose llama-server…" : nil
    }

    func fixProblem() {
        switch problemAction() {
        case "Load Anyway":
            guard let chat = problemChat else { return }
            clearProblem()
            resume(chat, anyway: true)  // macOS squeezes other apps; red pressure still refuses
        case "Update…":
            confirmingEngine = true
        case .some:
            settingsTab = .models
            showSettings?()
        case nil: return
        }
    }

    /// The mode the screen shows: New's choice, or the chat's own. None without a project
    /// (UI.md section 4: "No project" hides the mode).
    func shownMode() -> ChatMode? {
        switch screen {
        case .new: return newProject == nil ? nil : newMode
        case .chat(let id):
            guard let c = chats.first(where: { $0.chat == id }), c.project != nil else { return nil }
            return c.mode ?? .manual
        case .mission: return nil
        }
    }

    /// Your click in the mode menu, the only way a mode changes besides a plan card's
    /// Approve. A chat's change applies from its next step.
    func choose(mode: ChatMode) {
        switch screen {
        case .new: newMode = mode
        case .chat(let id): ask(.chatSet(chat: id, mode: mode)) { [weak self] _ in self?.refresh() }
        case .mission: break
        }
    }

    /// Links a Recents chat to a project.
    func moveChat(_ chat: UInt64, to project: UInt64) {
        ask(.chatSet(chat: chat, project: project)) { [weak self] _ in self?.refresh() }
    }
}

extension AppModel {
    static let openKey = "openProjects"

    /// Opens or closes a project in the sidebar, kept between launches.
    func setOpen(_ project: UInt64, _ open: Bool, defaults: UserDefaults = .standard) {
        if open { openProjects.insert(project) } else { openProjects.remove(project) }
        defaults.set(openProjects.sorted().map { Int($0) }, forKey: AppModel.openKey)
    }

    /// The projects open in the sidebar when the app last closed.
    static func savedOpen(_ defaults: UserDefaults = .standard) -> Set<UInt64> {
        Set((defaults.array(forKey: openKey) as? [Int] ?? []).map { UInt64($0) })
    }
}

import Foundation

/// What Settings changes (UI.md section 14). The core keeps and checks every setting; the app
/// keeps only its own look.
extension AppModel {
    /// Saves one setting, then reads them all back, so the screen shows what the core kept.
    func set(_ key: String, _ value: String) {
        ask(.settingsSet(key: key, value: value)) { [weak self] _ in self?.loadModels() }
    }

    /// The activity log, newest first; `more` asks for the next older page.
    func loadLog(more: Bool = false) {
        let before = more ? log.last?.time : nil
        ask(.logGet(before: before)) { [weak self] r in
            guard let self, case .log(let entries, let hasMore) = r else { return }
            self.log = (more ? self.log : []) + entries
            self.logMore = hasMore
        }
    }

    /// Deletes every chat, setting and log line. The core then exits and is started again.
    func deleteEverything() {
        ask(.dataDelete) { [weak self] _ in
            self?.forgetAll()
        }
    }

    /// Writes one chat as Markdown to a file you chose.
    func export(_ chat: UInt64, to path: String) {
        ask(.chatExport(chat: chat, path: path)) { _ in }
    }
}

/// Secret names you add to a project (Settings, Safety; GUARDRAILS section 8). The core checks
/// each name and keeps the list; the app sends the whole new list every time.
extension AppModel {
    /// Adds one name. Blank does nothing, and a name already there (any case, as the core
    /// matches) says so. `added` runs once the core has kept it.
    func addSecret(_ name: String, to project: UInt64, added: @escaping @MainActor () -> Void = {}) {
        let name = name.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !name.isEmpty, let have = self.project(project)?.secrets else { return }
        if have.contains(where: { $0.lowercased() == name.lowercased() }) {
            secretsProblem = "\(name) is already a secret name."
            return
        }
        setSecrets(have + [name], for: project, done: added)
    }

    func removeSecret(_ name: String, from project: UInt64) {
        guard let have = self.project(project)?.secrets, have.contains(name) else { return }
        setSecrets(have.filter { $0 != name }, for: project)
    }

    /// Sends the list; a refusal shows the core's own words. The project list is read again
    /// either way, so the screen shows what the core kept.
    private func setSecrets(_ list: [String], for project: UInt64, done: @escaping @MainActor () -> Void = {}) {
        secretsProblem = nil
        ask(
            .projectSet(project: project, secrets: list),
            failed: { [weak self] p in
                self?.secretsProblem = p.text
                self?.refresh()
            },
            then: { [weak self] _ in
                done()
                self?.refresh()
            })
    }
}

import Foundation

/// What Settings changes (UI.md section 14). The core keeps and checks every setting; the app
/// keeps only its own look.
extension AppModel {
    /// Saves one setting, then reads them all back, so the screen shows what the core kept.
    func set(_ key: String, _ value: String) {
        ask(.settingsSet(key: key, value: value)) { [weak self] _ in self?.loadModels() }
    }

    /// The llama.cpp in use: yours by its path, else the one that comes with the app.
    var engineText: String {
        if let yours = settings["engine_program"], !yours.isEmpty { return yours }
        guard let name = settings["engine_built_in"], !name.isEmpty else { return "Not chosen" }
        return "Built in (\(name))"
    }

    /// Yours is in use and the app has its own to go back to.
    var canUseBuiltIn: Bool {
        settings["engine_program"]?.isEmpty == false && settings["engine_built_in"]?.isEmpty == false
    }

    func useBuiltIn() { set("engine_program", "") }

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

    /// Storage used by part, and whether FileVault is on.
    func loadData() {
        ask(.dataGet) { [weak self] r in
            guard case .data(let d) = r else { return }
            self?.dataFacts = d
        }
    }

    /// Empties the activity log; the core keeps one line saying so.
    func clearLog() {
        ask(.logClear) { [weak self] _ in self?.loadLog() }
    }

    /// The whole activity log as plain text, oldest first, read page by page.
    func wholeLog(_ done: @escaping @MainActor (String) -> Void) {
        func page(_ before: UInt64?, _ got: [LogEntry]) {
            ask(.logGet(before: before)) { r in
                guard case .log(let entries, let more) = r else { return }
                if more, let last = entries.last {
                    page(last.time, got + entries)
                } else {
                    done(logText(got + entries))
                }
            }
        }
        page(nil, [])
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

/// The log as lines of "time  text", oldest first, in your time zone.
func logText(_ newestFirst: [LogEntry], zone: TimeZone = .current) -> String {
    let f = DateFormatter()
    (f.locale, f.timeZone, f.dateFormat) = (Locale(identifier: "en_US_POSIX"), zone, "yyyy-MM-dd HH:mm:ss")
    return newestFirst.reversed().map {
        "\(f.string(from: Date(timeIntervalSince1970: TimeInterval($0.time))))  \($0.text)\n"
    }
    .joined()
}

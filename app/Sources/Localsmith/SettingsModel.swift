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

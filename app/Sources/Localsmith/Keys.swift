import Foundation

/// The keys of UI.md section 16 that Stage 1 has: `⌘1`–`⌘9` open the sidebar's chats in order,
/// `⌘.` stops everything.
extension AppModel {
    /// Opens the nth chat in Recents, counting from 1. Nothing past the end.
    func openChat(number n: Int) {
        guard n >= 1, n <= min(9, chats.count) else { return }
        open(.chat(chats[n - 1].chat))
    }

    func stopEverything() {
        ask(.taskStopAll) { _ in }
    }
}

import Testing

@testable import Localsmith

private final class Core: Asking {
    var asked: [Ask] = []
    var pages: [[LogEntry]] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .logGet: done(.success(.log(pages.removeFirst(), more: !pages.isEmpty)))
        case .chatList: done(.success(.chats([])))
        case .chatOpen: done(.success(.messages([], more: false)))
        default: done(.success(.done))
        }
    }
}

@MainActor @Test func theLogPagesBackFromTheOldestShown() {
    let core = Core()
    core.pages = [[LogEntry(time: 9, text: "a"), LogEntry(time: 5, text: "b")], [LogEntry(time: 2, text: "c")]]
    let m = AppModel(link: core)
    m.loadLog()
    #expect(m.logMore)
    m.loadLog(more: true)
    #expect(core.asked == [.logGet(before: nil), .logGet(before: 5)])
    #expect(m.log.map(\.text) == ["a", "b", "c"])
    #expect(!m.logMore)
}

@MainActor @Test func deletingEverythingLeavesNothingOnScreen() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.chat(3))
    m.drafts[.chat(3)] = "unsent"
    m.apply(.text(TextEvent(chat: 3, message: 1, part: .text, text: "x")))
    m.deleteEverything()
    #expect(core.asked.last == .dataDelete)
    #expect(m.screen == .new && m.drafts.isEmpty && m.live.isEmpty && m.messages.isEmpty)
}

@MainActor @Test func exportGoesToThePathChosen() {
    let core = Core()
    AppModel(link: core).export(4, to: "/tmp/x.md")
    #expect(core.asked == [.chatExport(chat: 4, path: "/tmp/x.md")])
}

@MainActor @Test func deletingTheOpenChatGoesBackToNew() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.chat(3))
    m.drafts[.chat(3)] = "unsent"
    m.drafts[.new] = "kept"
    m.deleteChat(3)
    #expect(core.asked.contains(.chatDelete(chat: 3)))
    #expect(m.screen == .new && m.messages[3] == nil && m.drafts[.chat(3)] == nil && m.drafts[.new] == "kept")
}

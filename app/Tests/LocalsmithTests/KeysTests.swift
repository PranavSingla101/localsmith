import Testing

@testable import Localsmith

private final class Core: Asking {
    var asked: [Ask] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList:
            done(
                .success(
                    .chats(
                        (1...12).map {
                            ChatSummary(
                                chat: $0, title: "c\($0)", model: "m", effort: nil, state: .done, updated: 100 - $0)
                        })))
        case .chatOpen: done(.success(.messages([], more: false)))
        default: done(.success(.done))
        }
    }
}

@MainActor @Test func commandNumberOpensThatChatInTheSidebar() {
    let core = Core()
    let m = AppModel(link: core)
    m.refresh()
    m.openChat(number: 3)
    #expect(m.screen == .chat(3))
    m.openChat(number: 10)  // only 1 to 9
    m.openChat(number: 0)
    #expect(m.screen == .chat(3))
}

@MainActor @Test func commandDotStopsEverything() {
    let core = Core()
    AppModel(link: core).stopEverything()
    #expect(core.asked == [.taskStopAll])
}

@MainActor @Test func voiceOverHearsWhenAReplyEndsNotEachWord() {
    let core = Core()
    let m = AppModel(link: core)
    var heard: [String] = []
    m.announce = { heard.append($0) }
    m.refresh()
    m.apply(.text(TextEvent(chat: 2, message: 5, part: .text, text: "word")))
    m.apply(.task(TaskEvent(chat: 2, message: 5, state: .working, why: nil, tokens: nil)))
    #expect(heard.isEmpty)
    m.apply(.task(TaskEvent(chat: 2, message: 5, state: .done, why: nil, tokens: nil)))
    m.apply(.task(TaskEvent(chat: 2, message: 6, state: .failed, why: "no model", tokens: nil)))
    #expect(heard == ["Reply finished in c2", "Failed in c2: no model"])
}

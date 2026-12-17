import Foundation
import Testing

@testable import Localsmith

/// F18: summarising is offered at 80%, asked once, and shown as a divider, not a message.
private final class Core: Asking {
    var asked: [Ask] = []
    var refuse = false
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        if case .chatSummarise = ask, refuse {
            done(.failure(Problem(code: "failed", text: "no such chat")))
        } else {
            done(.success(.done))
        }
    }
}

@MainActor
private func full(_ m: AppModel, _ used: UInt32) {
    let parts = ContextParts(app: 1, notes: 0, messages: used - 1, files: 0, output: 0)
    m.apply(.context(ContextEvent(chat: 4, used: used, limit: 100, estimated: false, parts: parts)))
}

@MainActor @Test func theOfferShowsFrom80PercentUntilYouSummariseOrCloseIt() {
    let core = Core()
    let m = AppModel(link: core)
    m.refresh()
    full(m, 79)
    #expect(!m.offersSummary(4))
    full(m, 80)
    #expect(m.offersSummary(4))
    m.summarise(4)
    #expect(core.asked.last == .chatSummarise(chat: 4))
    #expect(!m.offersSummary(4), "asked: it says what happens next instead")
    m.apply(.task(TaskEvent(chat: 4, message: 9, state: .done, why: nil, tokens: nil)))
    #expect(m.offersSummary(4), "the next task ended, so it's offered again while still full")
    m.summaryDeclined.insert(4)
    #expect(!m.offersSummary(4))
}

@MainActor @Test func aRefusedSummaryIsSaidAndNotWaitedFor() {
    let core = Core()
    core.refuse = true
    let m = AppModel(link: core)
    m.refresh()
    m.summarise(4)
    #expect(!m.summariseAsked.contains(4))
    #expect(m.problem == "no such chat")
}

@Test func aSummaryIsADividerWithNoUndoAndTheMessagesStay() throws {
    let line = #"{"message": 5, "role": "summary", "text": "Goal: x", "state": "done", "time": 1}"#
    let s = try JSONDecoder().decode(Message.self, from: Data(line.utf8))
    let you = try JSONDecoder().decode(
        Message.self, from: Data(#"{"message": 4, "role": "user", "text": "hi", "state": "done", "time": 1}"#.utf8))
    let rows = ChatRow.build([you, s], live: [:], names: [:], steers: [])
    #expect(rows.contains(.divider(id: 5, text: "Older messages summarised for the model", undo: false)))
    #expect(!rows.contains { if case .agent = $0 { true } else { false } }, "the summary text isn't a reply")
}

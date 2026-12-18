import Foundation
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
        case .dataGet:
            done(.success(.data(DataFacts(storage: [Stored(part: "Undo copies", bytes: 4096)], filevault: false))))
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

@MainActor @Test func theWholeLogIsReadToTheEndAndWrittenOldestFirst() {
    let core = Core()
    core.pages = [[LogEntry(time: 120, text: "b"), LogEntry(time: 60, text: "a")], [LogEntry(time: 0, text: "start")]]
    var text = ""
    AppModel(link: core).wholeLog { text = $0 }
    #expect(core.asked == [.logGet(before: nil), .logGet(before: 60)])
    #expect(text.split(separator: "\n").map { String($0.split(separator: " ").last!) } == ["start", "a", "b"])
    let utc = logText([LogEntry(time: 1_796_342_400, text: "chat 3 deleted")], zone: TimeZone(identifier: "UTC")!)
    #expect(utc == "2026-12-04 00:00:00  chat 3 deleted\n")
}

@MainActor @Test func clearingTheLogAsksTheCoreThenShowsWhatIsLeft() {
    let core = Core()
    core.pages = [[LogEntry(time: 9, text: "activity log cleared")]]
    let m = AppModel(link: core)
    m.clearLog()
    #expect(core.asked == [.logClear, .logGet(before: nil)])
    #expect(m.log.map(\.text) == ["activity log cleared"])
}

@MainActor @Test func storageAndFileVaultComeFromTheCoreAndOnlyOffOrUnknownIsSaid() {
    let core = Core()
    let m = AppModel(link: core)
    m.loadData()
    #expect(core.asked == [.dataGet])
    #expect(m.dataFacts?.storage == [Stored(part: "Undo copies", bytes: 4096)])
    #expect(fileVaultLine(true) == nil)
    #expect(fileVaultLine(false)!.hasPrefix("FileVault is off"))
    #expect(fileVaultLine(nil) == "Couldn't tell whether FileVault is on.")
}

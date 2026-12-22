import Foundation
import Testing

@testable import Localsmith

/// F13: "undo" typed in a chat is the app's own Undo, never a message for the model.
private final class Core: Asking {
    var asked: [Ask] = []
    var project: UInt64? = 7
    var messages: [Message] = []
    /// What undoing to each message would change; none for one already undone.
    var items: [UInt64: [UndoItem]] = [:]
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList:
            let c = ChatSummary(
                chat: 4, title: "c", model: "m", effort: nil, state: .done, updated: 1, project: project)
            done(.success(.chats([c], projects: [])))
        case .chatOpen: done(.success(.messages(messages.reversed(), more: false)))
        case .chatSend: done(.success(.sent(message: 99)))
        case .taskSteer: done(.success(.steered(steer: 5)))
        case .undoPreview(let m): done(.success(.undo(items[m] ?? [])))
        default: done(.success(.done))
        }
    }
    var sent: Bool { asked.contains { ["chat.send", "task.steer"].contains($0.name) } }
}

private func you(_ id: UInt64, _ text: String, _ how: String?, _ state: TaskState = .done) -> Message {
    var m = Message(message: id, role: .user, text: text, thinking: nil, state: state, model: nil, time: id)
    let files = how.map { [Evidence.FileChange(path: "a.txt", how: $0)] } ?? []
    m.evidence = Evidence(files: files, commands: [], line: "")
    return m
}

private let back = [UndoItem(path: "a.txt", change: .recreate, conflict: false, gone: false)]

@MainActor private func type(_ text: String, _ core: Core) -> AppModel {
    let m = AppModel(link: core)
    m.refresh()
    m.open(.chat(4))
    m.drafts[.chat(4)] = text
    m.send()
    return m
}

@Test func onlyAMessageThatIsJustUndoCounts() {
    for t in ["undo", "Undo.", " UNDO that! ", "please undo", "undo it please", "undo the last change"] {
        #expect(UndoWords.only(t), "\(t)")
    }
    for t in ["undo the header colour", "add an undo button", "undo and redo", "", "please", "don't undo"] {
        #expect(!UndoWords.only(t), "\(t)")
    }
}

@MainActor @Test func typingUndoShowsWhatTheNewestChangeWouldGoBackToAndSendsNothing() {
    let core = Core()
    core.messages = [you(1, "make it", "created"), you(2, "delete it", "deleted"), you(3, "why?", nil)]
    core.items = [1: back, 2: back]
    let m = type("undo", core)
    #expect(m.undoing == Undoing(chat: 4, message: 2, items: back, before: "delete it"))
    #expect(!core.sent && m.drafts[.chat(4)] == nil)
    #expect(!core.asked.contains { $0.name == "undo.apply" }, "nothing changes until you click")
}

@MainActor @Test func aTaskAlreadyUndoneIsSteppedPastButNotFilesACommandChanged() {
    let core = Core()
    core.messages = [you(1, "make it", "created"), you(2, "delete it", "deleted")]
    core.items = [1: back]
    #expect(type("undo", core).undoing?.message == 1)
    core.messages[1] = you(2, "run it", "edited, then by a command")
    let m = type("undo", core)
    #expect(m.undoing == nil && m.problem == UndoWords.command && !core.sent)
}

@MainActor @Test func withNothingToUndoOrATaskRunningItSaysSoAndKeepsYourText() {
    let core = Core()
    core.messages = [you(1, "hi", nil)]
    var m = type("undo", core)
    #expect(m.problem == UndoWords.nothing && m.drafts[.chat(4)] == "undo" && !core.sent)
    core.messages = [you(1, "make it", "created"), you(2, "go on", nil, .working)]
    core.items = [1: back]
    m = type("undo", core)
    #expect(m.problem == UndoWords.running && m.undoing == nil && !core.sent)
}

@MainActor @Test func otherMessagesRecentsAndAnAttachedFileGoToTheModel() {
    let core = Core()
    core.messages = [you(1, "make it", "created")]
    core.items = [1: back]
    #expect(type("undo the title", core).undoing == nil && core.sent)
    core.project = nil
    core.asked = []
    #expect(type("undo", core).undoing == nil && core.sent, "a chat outside a project has no undo")
    core.project = 7
    core.asked = []
    let m = AppModel(link: core)
    m.refresh()
    m.open(.chat(4))
    m.attached[.chat(4)] = [Attach(path: "a.txt")]
    m.drafts[.chat(4)] = "undo"
    m.send()
    #expect(m.undoing == nil && core.sent)
}

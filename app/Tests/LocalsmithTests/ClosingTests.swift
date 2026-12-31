import AppKit
import Testing

@testable import Localsmith

/// D19 and D20: until 31 Dec, closing the window quit the app and stopped its task without a word.
private final class Core: Asking {
    var asked: [Ask] = []
    var chats: [ChatSummary] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList: done(.success(.chats(chats)))
        case .chatOpen:
            let m = Message(message: 5, role: .user, text: "hi", thinking: nil, state: .working, model: nil, time: 1)
            done(.success(.messages([m], more: false)))
        case .missionGet: break
        default: done(.success(.done))
        }
    }
    func opens(_ chat: UInt64) -> Int { asked.filter { $0 == .chatOpen(chat: chat) }.count }
}

private func chat(_ id: UInt64, _ state: TaskState) -> ChatSummary {
    ChatSummary(chat: id, title: "Fix cart \(id)", model: "m", effort: nil, state: state, updated: id)
}

@MainActor private func running(_ states: [TaskState]) -> (AppModel, Core) {
    let core = Core()
    core.chats = states.enumerated().map { chat(UInt64($0.offset + 1), $0.element) }
    let m = AppModel(link: core)
    m.coreStarted()
    m.refresh()
    return (m, core)
}

@MainActor @Test func closingTheWindowKeepsTheAppRunningAndTheDockBringsItBack() throws {
    let app = AppDelegate()
    #expect(!app.applicationShouldTerminateAfterLastWindowClosed(NSApplication.shared))
    let window = app.makeWindow()
    defer { window.orderOut(nil) }
    window.orderFront(nil)
    window.close()
    #expect(!window.isVisible && app.model.closed && !app.model.windowVisible)
    // With Settings still open, macOS says there are visible windows.
    #expect(!app.applicationShouldHandleReopen(NSApplication.shared, hasVisibleWindows: true))
    #expect(window.isVisible && !app.model.closed && app.model.windowVisible)
    #expect(app.applicationShouldHandleReopen(NSApplication.shared, hasVisibleWindows: true), "already there")
}

@MainActor @Test func aTaskThatEndsWhileTheWindowIsClosedIsReadWhenYouComeBack() {
    let (m, core) = running([.working])
    m.open(.chat(1))
    m.windowClosed()
    m.apply(.task(TaskEvent(chat: 1, message: 5, state: .done, why: nil, tokens: nil)))
    #expect(core.opens(1) == 1, "reading it would count as seen, and you haven't")
    m.windowOpened()
    #expect(core.opens(1) == 2 && m.messages[1] != nil && !m.closed)
    m.windowOpened()
    #expect(core.opens(1) == 2, "only if it was closed")
}

@MainActor @Test func missionControlReadsGitOnlyWhileItsWindowIsOpen() {
    let (m, core) = running([])
    m.open(.mission)
    #expect(core.asked.last == .missionGet(saved: false))
    m.missionAsking = false
    m.windowClosed()
    m.loadMission()
    #expect(core.asked.last == .missionGet(saved: true), "the Dock's number is enough")
}

@MainActor @Test func quittingAsksFirstOnlyIfItWouldStopSomething() {
    #expect(running([.done, .stopped, .failed, .interrupted]).0.quitWarning == nil)
    for state in [TaskState.queued, .loading, .working, .waiting] {
        let warning = running([.done, state]).0.quitWarning
        #expect(
            warning?.title == "A task is still running" && warning?.text.contains("“Fix cart 2”") == true, "\(state)")
    }
    let (m, _) = running([.working, .queued])
    #expect(m.quitWarning?.title == "2 tasks are still running")
    #expect(m.quitWarning?.text.contains("close the window instead") == true, "how to let them go on")
    m.coreStopped()
    #expect(m.quitWarning == nil, "nothing runs without the core")
    let (tests, _) = running([])
    tests.testing[2] = "running"
    #expect(tests.quitWarning?.title == "Tests are still running")
}

import Testing

@testable import Localsmith

/// A core with one chat whose task passed its check after changing a test.
private final class Core: Asking {
    var asked: [Ask] = []
    var state = TaskState.done
    var check = Evidence.Check(
        command: "make test", end: .passed, why: "exit code 0", tries: 1, tests: ["tests/t.py (edited)"], stale: false,
        files: "9f2c")
    var refuse: String?
    /// An answer held back, as while the check runs again.
    var held: CoreLink.Done?
    var holds = false

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList:
            let c = ChatSummary(chat: 1, title: "t", model: "m", effort: nil, state: state, updated: 1, project: 7)
            done(.success(.chats([c], projects: [])))
        case .chatOpen:
            var m = Message(
                message: 5, role: .user, text: "fix", thinking: nil, state: state, model: nil, time: 1)
            m.evidence = Evidence(files: [], commands: [], line: "x", check: check)
            done(.success(.messages([m], more: false, tasks: [])))
        case .testsAnswer(_, let keep):
            if let refuse { return done(.failure(Problem(code: "failed", text: refuse))) }
            if keep { check.kept = true }
            if holds { held = done } else { done(.success(.done)) }
        default: done(.success(.done))
        }
    }
}

@MainActor private func setUp(_ change: (Core) -> Void = { _ in }) -> (Core, AppModel) {
    let core = Core()
    change(core)
    let m = AppModel(link: core)
    m.refresh()
    m.open(.chat(1))
    return (core, m)
}

@MainActor @Test func attackKChangedTestsAreOfferedOnlyWhileTheResultCounts() {
    #expect(setUp().1.testsToAnswer(1)?.tests == ["tests/t.py (edited)"])
    let never: [(Evidence.Check.End, [String], Bool, Bool?)] = [
        (.failed, ["a"], false, nil), (.passed, [], false, nil), (.passed, ["a"], true, nil),
        (.passed, ["a"], false, true),
    ]
    for (end, tests, stale, kept) in never {
        let (_, m) = setUp {
            $0.check = Evidence.Check(
                command: "t", end: end, why: "", tries: 1, tests: tests, stale: stale, files: "", kept: kept)
        }
        #expect(m.testsToAnswer(1) == nil, "\(end) \(tests) \(stale)")
    }
    #expect(setUp { $0.state = .working }.1.testsToAnswer(1) == nil, "not while a task works")
}

@MainActor @Test func allowKeepsThemAndTheOfferGoes() {
    let (core, m) = setUp()
    m.answerTests(1, keep: true)
    #expect(core.asked.contains(.testsAnswer(message: 5, keep: true)))
    #expect(m.testsToAnswer(1) == nil && m.testing.isEmpty)
}

@MainActor @Test func denyShowsItsCheckRunningAndCantBeSentTwice() {
    let (core, m) = setUp { $0.holds = true }
    m.answerTests(1, keep: false)
    #expect(m.testing[7] == "running")
    m.answerTests(1, keep: false)
    #expect(core.asked.filter { $0.name == "tests.answer" }.count == 1)
    core.held?(.success(.done))
    #expect(m.testing[7] == nil)
}

@MainActor @Test func aRefusalSaysWhyAndReadsTheChatAgain() {
    let (core, m) = setUp { $0.refuse = "Files changed after this check, so it no longer counts" }
    let opened = core.asked.filter { $0.name == "chat.open" }.count
    m.answerTests(1, keep: false)
    #expect(m.problem?.contains("no longer counts") == true && m.testing.isEmpty)
    #expect(core.asked.filter { $0.name == "chat.open" }.count == opened + 1)
}

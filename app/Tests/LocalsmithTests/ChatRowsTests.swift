import SwiftUI
import Testing

@testable import Localsmith

private func msg(_ id: UInt64, _ role: Role, _ text: String, _ state: TaskState = .done, model: String? = nil)
    -> Message
{
    Message(message: id, role: role, text: text, thinking: nil, state: state, model: model, time: id)
}

@Test func aDividerShowsWhereTheModelChanged() {
    let rows = ChatRow.build(
        [
            msg(1, .user, "a"), msg(2, .assistant, "b", model: "g"),
            msg(3, .user, "c"), msg(4, .assistant, "d", model: "i"),
            msg(5, .user, "e"), msg(6, .assistant, "f", model: "i"),
        ], live: [:], names: ["i": "Inkling"])
    #expect(
        rows.filter { if case .divider = $0 { true } else { false } } == [.divider(id: 4, text: "Switched to Inkling")])
    #expect(rows.count == 7)
}

@Test func aStreamingReplyShowsUnderYourMessage() {
    let live = [UInt64(1): AppModel.Live(text: "Hel", thinking: "")]
    let rows = ChatRow.build([msg(1, .user, "hi", .working)], live: live, names: [:])
    #expect(rows == [.you(id: 1, text: "hi"), .agent(id: 1, text: "Hel")])
}

@Test func eachStateSaysWhatIsHappening() {
    func line(_ s: TaskState, _ l: AppModel.Live? = nil) -> ChatRow? {
        ChatRow.build([msg(1, .user, "hi", s)], live: l.map { [1: $0] } ?? [:], names: [:]).last
    }
    #expect(line(.queued) == .state(id: 1, text: "Waiting for the model", problem: false))
    #expect(line(.loading) == .state(id: 1, text: "Loading the model…", problem: false))
    #expect(line(.working) == .state(id: 1, text: "Reading…", problem: false))
    #expect(line(.working, .init(text: "", thinking: "x")) == .state(id: 1, text: "Thinking…", problem: false))
    #expect(line(.failed) == .state(id: 1, text: "Failed", problem: true))
    #expect(line(.done) == .you(id: 1, text: "hi"))
}

@Test func aSavedReplyIsNotShownTwice() {
    let live = [UInt64(1): AppModel.Live(text: "Hello", thinking: "")]
    let rows = ChatRow.build([msg(1, .user, "hi"), msg(2, .assistant, "Hello", model: "g")], live: live, names: [:])
    #expect(rows.count == 2)
}

@Test func eachToolCallIsARowAsItRunsAndOnceSaved() {
    func step(_ id: UInt64, _ what: String, _ state: StepState, _ result: String? = nil) -> StepEvent {
        StepEvent(chat: 1, message: 1, step: id, tool: "read_file", what: what, state: state, result: result)
    }
    var live = AppModel.Live(text: "Looking.", thinking: "")
    live.steps = [
        step(5, "Read a.rs", .done, "48 lines"), step(6, "Run make", .waiting), step(7, "Edit b.rs", .denied),
    ]
    let rows = ChatRow.build([msg(1, .user, "fix", .waiting)], live: [1: live], names: [:])
    #expect(
        Array(rows.dropFirst(2).prefix(3)) == [
            .step(id: 5, text: "Read a.rs · 48 lines", problem: false, tool: "read_file", state: .done),
            .step(id: 6, text: "Run make · needs you", problem: false, tool: "read_file", state: .waiting),
            .step(id: 7, text: "Edit b.rs · denied", problem: true, tool: "read_file", state: .denied),
        ])
    let saved = ChatRow.build([msg(1, .user, "fix"), msg(2, .tool, "Read a.rs")], live: [1: live], names: [:])
    #expect(saved == [.you(id: 1, text: "fix"), .step(id: 2, text: "Read a.rs", problem: false)], "not shown twice")
    var failed = msg(3, .tool, "Run make")
    failed.step = StepInfo(tool: "run_command", state: .failed)
    #expect(
        ChatRow.build([failed], live: [:], names: [:])
            == [.step(id: 3, text: "Run make", problem: true, tool: "run_command", state: .failed)],
        "a saved step keeps its tool and shows red when it failed")
}

@Test @MainActor func aStepEventReplacesItsOwnRow() {
    let m = AppModel(link: nil)
    let first = StepEvent(
        chat: 1, message: 1, step: 5, tool: "run_command", what: "Run make", state: .running, result: nil)
    m.apply(.step(first))
    let done = StepEvent(
        chat: 1, message: 1, step: 5, tool: "run_command", what: "Run make", state: .done, result: "exit code 0")
    m.apply(.step(done))
    #expect(m.live[1]?.steps == [done])
}

@Test func whyATaskEndedStaysUnderYourMessage() {
    var m = Message(message: 1, role: .user, text: "q", thinking: nil, state: .failed, model: "m", time: 1)
    m.why = "no model"
    #expect(ChatRow.build([m], live: [:], names: [:]).contains(.state(id: 1, text: "Failed: no model", problem: true)))
}

@Test func continueShowsOnlyUnderTheLastTaskWhenItStoppedOrWasInterrupted() {
    func resumes(_ list: [Message]) -> [ChatRow] {
        ChatRow.build(list, live: [:], names: [:]).filter { if case .resume = $0 { true } else { false } }
    }
    #expect(resumes([msg(1, .user, "a", .stopped)]) == [.resume(id: 1)])
    #expect(resumes([msg(1, .user, "a", .interrupted), msg(2, .tool, "Edit a.txt")]) == [.resume(id: 1)])
    #expect(resumes([msg(1, .user, "a", .interrupted), msg(2, .user, "b")]).isEmpty, "an older task")
    #expect(resumes([msg(1, .user, "a", .failed)]).isEmpty)
    #expect(resumes([msg(1, .user, "a", .done)]).isEmpty)
}

// MARK: Honest results (GUARDRAILS section 16)

private func ended(_ id: UInt64, _ line: String, files: [Evidence.FileChange] = [], ran: [Evidence.RanCommand] = [])
    -> Message
{
    var m = msg(id, .user, "fix")
    m.evidence = Evidence(files: files, commands: ran, line: line)
    return m
}

@Test func theEvidenceLineComesAfterEverythingTheTaskDidAndBeforeYourNextMessage() {
    let line = "1 file changed · No commands run · No check was run"
    let rows = ChatRow.build(
        [
            ended(1, line, files: [.init(path: "a.txt", how: "edited")]), msg(2, .tool, "Edit a.txt"),
            msg(3, .assistant, "Done."), msg(4, .user, "thanks"), msg(5, .assistant, "Sure."),
        ], live: [:], names: [:])
    #expect(rows[3] == .evidence(id: 1, line: line, details: ["Edited: a.txt"], red: []))
    #expect(rows[4] == .you(id: 4, text: "thanks"))
    #expect(rows.count == 6, "the second task has none, so it shows none")
}

@Test func attackKTheModelSayingItPassedMakesNoEvidenceLineOnlyTheAppsRecordDoes() {
    let claim = msg(2, .assistant, "3 files changed · 1 command · ✓ Check passed")
    let rows = ChatRow.build([msg(1, .user, "fix"), claim], live: [:], names: [:])
    #expect(!rows.contains { if case .evidence = $0 { true } else { false } }, "the model's text stays its text")
    #expect(rows.last == .agent(id: 2, text: "3 files changed · 1 command · ✓ Check passed"))
}

@Test func attackKAFailedCommandMarksTheEvidenceLineAsAProblem() {
    let failed = Evidence.RanCommand(command: "make test", end: "exit code 2", ok: false)
    let line = "No files changed · 1 command, 1 failed · No check was run"
    let rows = ChatRow.build([ended(1, line, ran: [failed]), msg(2, .assistant, "All passed")], live: [:], names: [:])
    #expect(
        rows.last == .evidence(id: 1, line: line, details: ["Ran make test · failed, exit code 2"], red: ["1 failed"]))
}

@Test func anUndoLeavesADividerThatCanBeUndoneAfterTheEvidenceLine() {
    let evidence = Evidence(files: [], commands: [], line: "1 file changed")
    var you = msg(1, .user, "a")
    you.evidence = evidence
    let rows = ChatRow.build(
        [you, msg(2, .assistant, "b", model: "i"), msg(3, .divider, "Undid to here"), msg(4, .user, "c")],
        live: [:], names: [:])
    #expect(rows.map(\.id) == ["y1", "a2", "e1", "d3", "y4"])
    #expect(rows[3] == .divider(id: 3, text: "Undid to here", undo: true))
}

@Test func undoChangesEveryFileButConflictsYouDidntTickAndLostCopies() {
    let items = [
        UndoItem(path: "a", change: .restore, conflict: false, gone: false),
        UndoItem(path: "b", change: .restore, conflict: true, gone: false),
        UndoItem(path: "c", change: .recreate, conflict: false, gone: true),
        UndoItem(path: "d", change: .remove, conflict: false, gone: false),
    ]
    var u = Undoing(chat: 1, message: 2, items: items)
    #expect(u.changing.map(\.path) == ["a", "d"])
    u.take.insert("b")
    #expect(u.changing.map(\.path) == ["a", "b", "d"])
    #expect(Undoing.line(items[3]) == "Move d to the Trash (the agent made it)")
}

@Test func steersShowWaitingAtTheEndAndReadOnesInPlace() {
    var live = AppModel.Live(text: "Ok", thinking: "")
    live.steps = [StepEvent(chat: 1, message: 1, step: 5, tool: "read_file", what: "Read a", state: .done, result: nil)]
    live.read = [AppModel.Read(id: 6, text: "tabs", after: 1)]
    let rows = ChatRow.build(
        [msg(1, .user, "hi", .working)], live: [1: live], names: [:], steers: [AppModel.Steer(id: 2, text: "later")])
    #expect(
        rows.suffix(3) == [
            .step(id: 5, text: "Read a", problem: false, tool: "read_file"),
            .steer(id: 6, text: "tabs", waiting: false),
            .steer(id: 2, text: "later", waiting: true),
        ])
    let saved = ChatRow.build([msg(1, .user, "hi"), msg(2, .steer, "tabs")], live: [:], names: [:])
    #expect(saved.last == .steer(id: 2, text: "tabs", waiting: false), "a read steer is not a task")
}

// MARK: Auto-check (F14)

private func checkedTask(_ end: Evidence.Check.End, tests: [String] = [], stale: Bool = false, line: String) -> Message
{
    var m = msg(1, .user, "fix")
    let check = Evidence.Check(
        command: "make test", end: end, why: "exit code 0", tries: 2, tests: tests, stale: stale, files: "9f2c")
    m.evidence = Evidence(files: [.init(path: "a.py", how: "edited")], commands: [], line: line, check: check)
    return m
}

@Test func aCheckRowIsAStepFromTheAppRedWhenItFailed() {
    let rows = ChatRow.build(
        [msg(1, .user, "fix"), msg(2, .check, "Localsmith check: make test · ✕ Check failed", .failed)],
        live: [:], names: [:])
    #expect(
        rows.last
            == .step(
                id: 2, text: "Localsmith check: make test · ✕ Check failed", problem: true, tool: "check",
                state: .failed))
}

/// 31 Dec: a pass was said three times: in this row's words, its tick, and the evidence line.
@Test func aPassedCheckSaysSoOnceInTheEvidenceLine() {
    let line = "1 file changed · No commands run · ✓ Check passed"
    let saved = msg(2, .check, "Localsmith check: make test · ✓ Check passed")
    let row = ChatRow.step(id: 2, text: "Localsmith check: make test", problem: false, tool: "check", state: .done)
    let rows = ChatRow.build([checkedTask(.passed, line: line), saved], live: [:], names: [:])
    #expect(rows.contains(row))
    guard case .evidence(_, line, _, _) = rows.last else {
        Issue.record("the words are in the evidence line")
        return
    }
    func live(_ tool: String, _ what: String, _ result: String) -> ChatRow {
        ChatRow.step(StepEvent(chat: 1, message: 1, step: 2, tool: tool, what: what, state: .done, result: result))
    }
    #expect(live("check", "Localsmith check: make test", "✓ Check passed") == row, "as it streams too")
    let changed = "Localsmith check: make test · Check passed, but tests were changed"
    guard
        case .step(_, changed, _, _, _, _) = live(
            "check", "Localsmith check: make test", "Check passed, but tests were changed")
    else {
        Issue.record("any other result keeps its words")
        return
    }
    guard case .step(_, "Run x · ✓ Check passed", _, _, _, _) = live("run_command", "Run x", "✓ Check passed") else {
        Issue.record("only the app's own check")
        return
    }
}

@Test func aPassedCheckShowsItsTriesAndIsNoProblem() {
    let line = "1 file changed · No commands run · ✓ Check passed"
    let rows = ChatRow.build([checkedTask(.passed, line: line)], live: [:], names: [:])
    let details = ["Edited: a.py", "Check make test · passed, exit code 0 · 2 tries"]
    #expect(rows.last == .evidence(id: 1, line: line, details: details, red: []))
}

@Test func editedTestsMarkAPassedCheckAndListTheFiles() {
    let line = "1 file changed · No commands run · Check passed, but tests were changed"
    let rows = ChatRow.build([checkedTask(.passed, tests: ["tests/t.py (edited)"], line: line)], live: [:], names: [:])
    guard case .evidence(_, let shown, let details, let red) = rows.last else {
        Issue.record()
        return
    }
    #expect(shown == line && red == ["Check passed, but tests were changed"])
    #expect(details.last == "Test or control file changed: tests/t.py (edited)")
}

@Test func aStaleOrFailedCheckIsNeverShownAsAPass() {
    for end in [Evidence.Check.End.failed, .timeout, .notRun, .stopped] {
        let rows = ChatRow.build([checkedTask(end, line: "x")], live: [:], names: [:])
        guard case .evidence(_, _, _, let red) = rows.last else {
            Issue.record()
            return
        }
        #expect(red == ["x"], "\(end)")
    }
    let stale = "1 file changed · No commands run · Check out of date: it passed before later changes"
    let rows = ChatRow.build([checkedTask(.passed, stale: true, line: stale)], live: [:], names: [:])
    guard case .evidence(_, let shown, _, _) = rows.last else {
        Issue.record()
        return
    }
    #expect(shown == stale && !shown.contains("✓"))
}

/// 23 Dec: "No check was run" was red after a task whose tests had passed.
@Test func onlyWhatWentWrongIsRedAndTestsTheModelRanAreNamedAsItsChoice() throws {
    func row(_ end: Evidence.Tests.End, _ words: String) throws -> (details: [String], red: [String]) {
        var m = ended(
            1, "3 files changed · 6 commands, 1 failed · \(words)",
            ran: [
                .init(
                    command: "cp a b", end: "exit code 1: commands can't reach your home folder or Desktop", ok: false)
            ])
        m.evidence?.tests = .init(
            command: "make test | tail", end: end, why: "exit code 0", tests: [.init(path: "test_a.py", how: "edited")],
            after: ["report.html"], stale: false, files: "f")
        guard case .evidence(_, _, let details, let red) = ChatRow.build([m], live: [:], names: [:]).last else {
            throw CancellationError()
        }
        return (details, red)
    }
    let passed = try row(.passed, "Tests passed")
    #expect(passed.red == ["1 failed"])
    #expect(
        passed.details == [
            "Ran cp a b · failed, exit code 1: commands can't reach your home folder or Desktop",
            "Tests the model chose to run: make test | tail · passed",
            "Test or control file edited: test_a.py", "Changed after the tests: report.html",
        ])
    #expect(try row(.unknown, "Test result not known").red == ["1 failed"])
    #expect(try row(.failed, "✕ Tests didn't pass").red == ["1 failed", "✕ Tests didn't pass"])
    #expect(try row(.partly, "x").red == ["1 failed", "x"])
}

@MainActor @Test func theResultLineColoursOnlyItsRedParts() {
    let text = EvidenceView.coloured("6 commands, 1 failed · No check was run", red: ["1 failed"])
    let red = text.runs.filter { $0.foregroundColor == Color(Look.red) }.map { String(text[$0.range].characters) }
    #expect(red == ["1 failed"])
}

@Test func whyAStepDidntWorkStillShowsWhenTheChatIsOpenedAgain() {
    var m = msg(2, .tool, "Run cp a ~/Desktop")
    m.step = StepInfo(tool: "run_command", state: .blocked)
    m.why = "commands have no network"
    let rows = ChatRow.build([msg(1, .user, "fix"), m], live: [:], names: [:])
    guard case .step(_, let text, let problem, _, _, _) = rows.last else {
        Issue.record("no step")
        return
    }
    #expect(text == "Run cp a ~/Desktop · blocked: commands have no network" && problem)
}

@Test func attackHAQuoteNotOnThePageIsAProblemAndListedFirst() {
    var m = Message(message: 1, role: .user, text: "q", thinking: nil, state: .done, model: "m", time: 1)
    func row(_ quotes: [Evidence.Quote]) -> ChatRow? {
        m.evidence = Evidence(files: [], commands: [], line: "from the core", quotes: quotes)
        return ChatRow.build([m], live: [:], names: [:]).last
    }
    let found = Evidence.Quote(text: "free for schools", page: "https://a.com/p", given: true)
    let bare = Evidence.Quote(text: "billed yearly", page: "https://a.com/p", given: false)
    let lost = Evidence.Quote(text: "free for all", given: false)
    #expect(
        row([found, bare])
            == .evidence(
                id: 1, line: "from the core",
                details: [
                    "“free for schools” · https://a.com/p",
                    "“billed yearly” · https://a.com/p, an address the answer doesn't give",
                ], red: []))
    guard case .evidence(_, _, let details, let red) = row([found, lost]) else {
        Issue.record("no evidence line")
        return
    }
    #expect(red == ["from the core"] && details.first == "✕ Not on any page it read: “free for all”")
}

@Test func thinkingIsItsOwnRowAboveTheReply() {
    func rows(_ text: String) -> [ChatRow] {
        let m = Message(message: 2, role: .assistant, text: text, thinking: "Hm", state: .done, model: "m", time: 2)
        return ChatRow.build([m], live: [:], names: [:])
    }
    #expect(rows("Sure") == [.thinking(id: 2, text: "Hm"), .agent(id: 2, text: "Sure")])
    #expect(rows("") == [.thinking(id: 2, text: "Hm")], "no empty reply under it")
}

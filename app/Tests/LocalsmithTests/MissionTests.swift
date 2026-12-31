import Foundation
import Testing

@testable import Localsmith

/// F19 and UI.md section 5: the page lays out the core's order, Review only opens the chat,
/// `×` hides only what may be hidden, Continue puts a brief in the box and sends nothing, and
/// Run tests shows what it waits for.
private final class Core: Asking {
    var asks: [Ask] = []
    var facts = sampleFacts()
    /// Answers held back, to test a burst of asks.
    var holding = false
    var held: [CoreLink.Done] = []
    var tests: Result<Reply, Problem>?

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asks.append(ask)
        switch ask {
        case .missionGet: if holding { held.append(done) } else { done(.success(.mission(facts))) }
        case .chatList: done(.success(.chats([chat(3, project: 2), chat(4, project: 2, updated: 9)], projects: [])))
        case .chatOpen: done(.success(.messages([], more: false)))
        case .projectCheck: if let tests { done(tests) } else { held.append(done) }
        default: done(.success(.done))
        }
    }

    var gets: Int { asks.filter { if case .missionGet = $0 { true } else { false } }.count }
}

private func chat(_ id: UInt64, project: UInt64? = nil, updated: UInt64 = 1) -> ChatSummary {
    ChatSummary(chat: id, title: "c\(id)", model: "m", effort: nil, state: .done, updated: updated, project: project)
}

private func task(_ chat: UInt64, _ state: String, approval: UInt64? = nil) -> MissionTask {
    MissionTask(
        chat: chat, message: chat * 10, title: "t\(chat)", project: 2, state: state, at: 100, approval: approval)
}

private func item(_ rank: UInt8, _ kind: String, key: String, chat: UInt64? = nil, project: UInt64? = 2) -> Attention {
    Attention(
        key: key, rank: rank, kind: kind, title: kind, project: project, chat: chat, message: chat.map { $0 * 10 })
}

private func check(_ end: Evidence.Check.End, stale: Bool = false) -> ProjectTests {
    ProjectTests(
        result: .init(command: "make test", end: end, why: "", tries: 1, tests: [], stale: stale, files: "f"),
        output: "", at: 50)
}

private func project(_ id: UInt64, quiet: Bool? = nil) -> MissionProject {
    MissionProject(
        id: id, name: "p\(id)", git: "yes", branch: "main", uncommitted: 2, unpushed: 0,
        notes: MissionNotes(
            files: [], open: 1, next: NoteItem(text: "Fix tax", file: "TASKS.md", line: 3), waiting: [], conflicts: []),
        quiet: quiet, next: NextStep(text: "Fix tax", from: "notes", source: "TASKS.md, line 3"))
}

private func sampleFacts() -> MissionFacts {
    MissionFacts(
        needs: [task(1, "waiting", approval: 7)], running: [task(5, "working"), task(6, "queued")],
        failed: [task(8, "failed")],
        done: [task(3, "done"), task(4, "done")],
        projects: [project(1), project(2), project(9, quiet: true)],
        order: [
            item(1, "approval", key: "approval:7", chat: 1), item(2, "failed", key: "failed:80", chat: 8),
            item(3, "notes", key: "notes:2:TASKS.md:ab"), item(4, "unseen", key: "done:40", chat: 4),
            item(5, "left", key: "left:2"),
        ],
        heading: "3 things need you")
}

@MainActor @Test func thePageIsTheCoresOrderWithWorkLeftFirstAndQuietProjectsTucked() {
    let page = AppModel.page(sampleFacts())
    #expect(page.needs.map(\.kind) == ["approval", "failed", "notes"], "ranks 1 to 3, in order")
    #expect(page.done.map(\.chat) == [4], "one you've seen is gone")
    #expect(page.running.map(\.chat) == [5, 6])
    #expect(page.projects.map(\.id) == [2, 1], "work left for 3 days first")
    #expect(page.quiet.map(\.id) == [9], "under Show 1 more")
    #expect(AppModel.ago(100, now: Date(timeIntervalSince1970: 100 + 12 * 60)) == "12 min")
    #expect(AppModel.ago(100, now: Date(timeIntervalSince1970: 100 + 2 * 86400)) == "2 days")
}

/// 31 Dec: a task waiting for you was under Needs you and under Running.
@MainActor @Test func aTaskWaitingForYouIsListedOnce() {
    var facts = sampleFacts()
    facts.running = [task(1, "waiting"), task(5, "working"), task(6, "queued")]
    let page = AppModel.page(facts)
    #expect(page.needs.contains { $0.kind == "approval" && $0.chat == 1 })
    #expect(page.running.map(\.chat) == [5, 6], "it's under Needs you already")
    facts.order.removeAll { $0.kind == "approval" }
    #expect(AppModel.page(facts).running.map(\.chat) == [1, 5, 6], "never listed nowhere")
}

@MainActor @Test func aBurstOfTaskEventsAsksForThePageTwiceAtMost() {
    let core = Core()
    let m = AppModel(link: core)
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .working, why: nil, tokens: nil)))
    #expect(core.gets == 0, "nothing asked until the page has been read once")
    m.open(.mission)
    #expect(m.needsYou == 3 && m.mission?.heading == "3 things need you")
    core.holding = true
    for s in [TaskState.loading, .working, .done] {
        m.apply(.task(TaskEvent(chat: 1, message: 1, state: s, why: nil, tokens: nil)))
    }
    #expect(core.gets == 2)
    core.holding = false
    core.held.removeFirst()(.success(.mission(core.facts)))
    #expect(core.gets == 3, "one more after the answer, for the events meanwhile")
    #expect(!m.missionAsking)
}

@MainActor @Test func gitReadAgainReplacesItsProjectAndTheOrder() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.mission)
    var p = project(2)
    p.warning = "Tests failed"
    m.apply(.mission(MissionEvent(project: p, order: [], heading: "All clear")))
    #expect(m.mission?.projects.first { $0.id == 2 }?.warning == "Tests failed")
    #expect(m.mission?.heading == "All clear" && m.needsYou == 0)
}

@MainActor @Test func savedFactsSayCheckingUntilReadAgainAndGitIsReadOnlyForThePage() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.mission)
    #expect(core.asks.last == .missionGet() && m.missionChecking == [1, 2, 9])
    var p = project(2)
    p.warning = "10 uncommitted"
    #expect(AppModel.warning(p, checking: true) == "10 uncommitted · checking…")
    #expect(AppModel.warning(p, checking: false) == "10 uncommitted")
    #expect(AppModel.warning(project(9), checking: true) == nil, "nothing old to warn about")
    m.apply(.mission(MissionEvent(project: p, order: [], heading: "")))
    #expect(m.missionChecking == [1, 9], "read again")
    m.continueProject(project(9))
    #expect(m.drafts[.new] == "Let's continue in p9.", "neither git's old counts nor old notes reach the model")
    core.asks = []
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .done, why: nil, tokens: nil)))
    #expect(core.asks.contains(.missionGet(saved: true)), "on another screen git isn't read")
    #expect(m.missionChecking == [1, 9])
}

@MainActor @Test func aProjectsSecondLineIsNeverBlankWhenSomethingIsKnown() {
    var p = project(2)
    p.commit = "Add VAT"
    #expect(AppModel.under(p) == "Next: Fix tax")
    p.next = nil
    #expect(AppModel.under(p) == "Last: Add VAT")
    p.notes = MissionNotes(files: [], open: 0, waiting: [], conflicts: ["TODO.md is old"])
    #expect(AppModel.under(p) == "Notes: TODO.md is old")
    p.warning = "Tests failed"
    #expect(
        AppModel.brief(p)
            == "Let's continue in p2.\nOn main: 2 uncommitted.\nLast commit: Add VAT\nTests failed last time.\nNotes may be out of date: TODO.md is old"
    )
    p.next = NextStep(text: "Open `index.html`", from: "notes", source: "TODO.md, line 1")
    #expect(AppModel.under(p) == "Next: Open index.html", "no raw backticks")
}

@MainActor @Test func reviewOnlyOpensTheChatAndApprovalsAndFailuresCantBeHidden() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.mission)
    let order = core.facts.order
    m.openItem(order[0])
    #expect(m.screen == .chat(1))
    #expect(!core.asks.contains { if case .answer = $0 { true } else { false } }, "Mission Control never approves")
    core.asks = []
    m.hide(order[0])
    m.hide(order[1])
    m.hide(order[4])
    #expect(core.asks.isEmpty)
}

@MainActor @Test func xHidesANoteUntilLocalMidnightAndClearsAFinishedTask() {
    let core = Core()
    let m = AppModel(link: core)
    m.now = { Date(timeIntervalSince1970: 1_797_200_000) }
    m.open(.mission)
    core.asks = []
    m.hide(core.facts.order[2])
    m.hide(core.facts.order[3])
    m.clearDone(core.facts.done[0])
    let midnight = AppModel.tomorrow(after: m.now())
    #expect(
        Array(core.asks.filter { if case .missionHide = $0 { true } else { false } })
            == [
                .missionHide(key: "notes:2:TASKS.md:ab", until: midnight), .missionHide(key: "done:40"),
                .missionHide(key: "done:30"),
            ])
    let start = Calendar.current.startOfDay(for: m.now()).timeIntervalSince1970
    #expect(Double(midnight) > m.now().timeIntervalSince1970 && Double(midnight) - start <= 25 * 3600)
}

@MainActor @Test func aQueuedTaskIsRemovedByStoppingIt() {
    let core = Core()
    let m = AppModel(link: core)
    m.stop(message: 60)
    #expect(core.asks == [.taskStop(message: 60)])
}

@MainActor @Test func continuePutsABriefInTheLastChatAndSendsNothing() {
    let core = Core()
    let m = AppModel(link: core)
    m.refresh()
    var p = project(2)
    p.tests = check(.failed)
    m.continueProject(p)
    #expect(m.screen == .chat(4), "the project's latest chat")
    #expect(
        m.drafts[.chat(4)]
            == "Let's continue in p2.\nOn main: 2 uncommitted.\nNext (TASKS.md, line 3): Fix tax\nTests failed last time (make test)."
    )
    #expect(!core.asks.contains { if case .chatSend = $0 { true } else { false } })
    m.drafts[.chat(4)] = "mine"
    m.continueProject(p)
    #expect(m.drafts[.chat(4)] == "mine", "your unsent text stays")
    p.tests = check(.failed, stale: true)
    #expect(!AppModel.brief(p).contains("failed"), "an out-of-date result isn't news")
    m.continueProject(project(7))
    #expect(m.screen == .new && m.newProject == 7 && m.drafts[.new]?.hasPrefix("Let's continue in p7.") == true)
}

@MainActor @Test func runTestsShowsItsStateThenTheResult() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.mission)
    m.runTests(2)
    #expect(core.asks.last == .projectCheck(project: 2))
    #expect(m.testing[2] == "waiting")
    m.apply(.testing(TestingEvent(project: 2, state: "running")))
    #expect(m.testing[2] == "running")
    m.runTests(2)
    #expect(core.asks.filter { $0 == .projectCheck(project: 2) }.count == 1, "one at a time")
    core.holding = true
    core.held.removeFirst()(.success(.tests(TestsDone(project: 2, tests: check(.passed)))))
    #expect(m.testing[2] == nil)
    #expect(m.mission?.projects.first { $0.id == 2 }?.tests?.result.end == .passed)
    #expect(core.gets == 2, "then read again, for the warning")
    core.holding = false
    core.tests = .failure(Problem(code: "bad_fields", text: "Set a check command first"))
    m.runTests(1)
    #expect(m.testing[1] == nil && m.problem == "Set a check command first")
}

@MainActor @Test func aTaskEndingInAChatNotInFrontDoesntReadItSoItStaysUnseen() {
    let core = Core()
    let m = AppModel(link: core)
    m.open(.chat(3))
    m.open(.mission)
    core.asks = []
    m.apply(.task(TaskEvent(chat: 3, message: 30, state: .done, why: nil, tokens: nil)))
    #expect(!core.asks.contains { if case .chatOpen = $0 { true } else { false } })
    #expect(m.messages[3] == nil, "read again when you open it")
    m.open(.chat(3))
    core.asks = []
    m.apply(.task(TaskEvent(chat: 3, message: 31, state: .done, why: nil, tokens: nil)))
    #expect(core.asks.contains(.chatOpen(chat: 3)), "in front: read, so seen")
}

@MainActor @Test func runTestsLabelsSayWhenAResultIsOutOfDate() {
    #expect(RunTests.result(check(.failed)) == "Failed")
    #expect(RunTests.result(check(.failed, stale: true)) == "Failed, out of date: files changed since")
    #expect(RunTests.colour(check(.failed, stale: true)) == Look.quiet)
}

@MainActor @Test func aNextStepTheModelWroteSaysSoOnThePageAndInTheBrief() {
    var p = project(2)
    #expect(p.next?.label == "Fix tax")
    p.next = NextStep(text: "Test refunds", from: "model", source: "model's note in Fix cart")
    #expect(p.next?.label == "Test refunds · model's note")
    #expect(AppModel.brief(p).contains("Next (model's note in Fix cart): Test refunds"))
    p.next = NextStep(text: "Edit cart", from: "tasks", source: "model's Tasks in Fix cart")
    #expect(p.next?.label == "Edit cart · model's note")
    p.next = nil
    #expect(!AppModel.brief(p).contains("Next"), "a missing step breaks nothing")
}

@MainActor @Test func aProjectsTipSaysOnlyWhatsKnownAndFromWhere() {
    let now = Date(timeIntervalSince1970: 100 + 7200)
    var p = project(2)
    (p.commit, p.committed, p.read) = ("Add VAT", 100, 100)
    #expect(
        AppModel.details(p, now: now) == [
            MissionFact(name: "Next", text: "Fix tax", source: "TASKS.md, line 3"),
            MissionFact(name: "Last", text: "Add VAT · 2 h", source: "git, on main"),
        ])
    (p.next, p.uncommitted, p.why) = (nil, 0, "Couldn't refresh")
    #expect(
        AppModel.details(p, now: now) == [
            MissionFact(name: "Last", text: "Add VAT · 2 h", source: "git, on main, read 2 h earlier")
        ], "no Not known")
    p.notes = MissionNotes(files: [], open: 0, waiting: [], conflicts: ["TODO.md is old"])
    #expect(
        AppModel.tip(p, now: now)
            == "Couldn't refresh\nLast: Add VAT · 2 h (git, on main, read 2 h earlier)\nNotes disagree: TODO.md is old")
}

/// The page left open overnight showed the night before's facts.
@MainActor @Test func comingBackToTheAppReadsAnOpenPageAgainOnceAMinuteAtMost() {
    let core = Core()
    let m = AppModel(link: core)
    var time = Date(timeIntervalSince1970: 1_797_200_000)
    m.now = { time }
    m.open(.mission)
    m.cameToFront()
    #expect(core.gets == 1, "just read")
    time += 60
    m.cameToFront()
    #expect(core.gets == 2)
    m.open(.new)
    time += 600
    m.cameToFront()
    #expect(core.gets == 2, "the page isn't showing")
}

import Foundation
import Testing

@testable import Localsmith

/// A core that answers at once from a table, and keeps what it was asked.
private final class FakeCore: Asking {
    var asked: [Ask] = []
    var answer: (Ask) -> Result<Reply, Problem> = { _ in .success(.done) }
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        done(answer(ask))
    }
}

private func msg(_ id: UInt64, _ role: Role, _ text: String, _ state: TaskState = .done) -> Message {
    Message(message: id, role: role, text: text, thinking: nil, state: state, model: "m", time: id)
}

private func chat(_ id: UInt64, updated: UInt64) -> ChatSummary {
    ChatSummary(chat: id, title: "c\(id)", model: "m", effort: nil, state: .done, updated: updated)
}

@MainActor
private func model(_ core: FakeCore) -> AppModel {
    AppModel(link: core)
}

@MainActor @Test func recentsAreNewestFirst() {
    let core = FakeCore()
    core.answer = { _ in .success(.chats([chat(1, updated: 5), chat(2, updated: 9), chat(3, updated: 1)])) }
    let m = model(core)
    m.refresh()
    #expect(m.chats.map(\.chat) == [2, 1, 3])
}

@MainActor @Test func openingAChatShowsItsMessagesOldestFirst() {
    let core = FakeCore()
    core.answer = { _ in .success(.messages([msg(2, .assistant, "hi"), msg(1, .user, "hello")], more: false)) }
    let m = model(core)
    m.open(.chat(7))
    #expect(m.screen == .chat(7))
    #expect(m.messages[7]?.map(\.message) == [1, 2])
}

@MainActor @Test func sendingFromNewMakesAChatAndOpensIt() {
    let core = FakeCore()
    core.answer = { a in
        switch a {
        case .chatCreate: .success(.created(chat: 4, message: 10))
        case .chatList: .success(.chats([chat(4, updated: 1)]))
        default: .success(.messages([msg(10, .user, "fix it", .queued)], more: false))
        }
    }
    let m = model(core)
    m.drafts[.new] = "  fix it \n"
    m.newModel = "gemma"
    m.newEffort = .low
    m.send()
    #expect(core.asked.first == .chatCreate(text: "fix it", model: "gemma", effort: .low))
    #expect(m.screen == .chat(4))
    #expect(m.drafts[.new] == nil)
    #expect(m.newModel == nil)
    #expect(m.activeTask(in: 4) == 10)
}

@MainActor @Test func anEmptyDraftIsNotSent() {
    let core = FakeCore()
    let m = model(core)
    m.drafts[.new] = "   \n"
    m.send()
    #expect(core.asked.isEmpty)
}

@MainActor @Test func eachScreenKeepsItsOwnDraft() {
    let core = FakeCore()
    core.answer = { _ in .success(.sent(message: 3)) }
    let m = model(core)
    m.drafts[.new] = "later"
    m.drafts[.chat(1)] = "now"
    m.screen = .chat(1)
    m.send()
    #expect(core.asked.first == .chatSend(chat: 1, text: "now"))
    #expect(m.drafts[.new] == "later")
}

@MainActor @Test func streamedTextGrowsThenTheSavedReplyReplacesIt() {
    let core = FakeCore()
    var saved = [msg(1, .user, "hi", .working)]
    core.answer = { a in
        if case .chatOpen = a { return .success(.messages(saved.reversed(), more: false)) }
        return .success(.chats([]))
    }
    let m = model(core)
    m.open(.chat(1))
    m.apply(.text(TextEvent(chat: 1, message: 1, part: .thinking, text: "hmm")))
    m.apply(.text(TextEvent(chat: 1, message: 1, part: .text, text: "Hel")))
    m.apply(.text(TextEvent(chat: 1, message: 1, part: .text, text: "lo")))
    #expect(m.live[1] == AppModel.Live(text: "Hello", thinking: "hmm"))
    #expect(m.activeTask(in: 1) == 1)
    saved = [msg(1, .user, "hi"), msg(2, .assistant, "Hello")]
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .done, why: nil, tokens: nil)))
    #expect(m.live[1] == nil)
    #expect(m.messages[1]?.map(\.text) == ["hi", "Hello"])
    #expect(m.activeTask(in: 1) == nil)
}

@MainActor @Test func aTaskStoppedByALimitSaysWhy() {
    let core = FakeCore()
    core.answer = { _ in .success(.chats([])) }
    let m = model(core)
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .stopped, why: "it reached 30 steps", tokens: nil)))
    #expect(m.problem == "it reached 30 steps")
}

@MainActor @Test func anOpenChatSaysWhyItself() {
    let core = FakeCore()
    let m = model(core)
    m.screen = .chat(1)
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .failed, why: "no model", tokens: nil)))
    #expect(m.problem == nil, "it's under the message")
    m.apply(.task(TaskEvent(chat: 1, message: 1, state: .failed, why: "it doesn't fit: too big", tokens: nil)))
    #expect(m.problem == nil, "so is its button (LoadStateTests)")
}

@MainActor @Test func continueSendsAnOrdinaryMessage() {
    let core = FakeCore()
    let m = model(core)
    m.resume(7)
    #expect(core.asked == [.chatSend(chat: 7, text: "Continue")])
}

@MainActor @Test func aModelThatDoesntFitOffersLoadAnyway() {
    let core = FakeCore()
    let m = model(core)
    let why = "it doesn't fit: needs about 8.8 GB, 7.8 GB can be freed"
    m.apply(.task(TaskEvent(chat: 3, message: 5, state: .failed, why: why, tokens: nil)))
    #expect(m.problemAction() == "Load Anyway")
    m.fixProblem()
    let sends = core.asked.filter { if case .chatSend = $0 { true } else { false } }
    #expect(sends == [.chatSend(chat: 3, text: "Continue", anyway: true)])
    #expect(m.problem == nil && m.problemAction() == nil, "pressed once, then gone")
    let over = "it can't load on this Mac: needs about 25.0 GB, more than the 21.3 GB macOS lets the graphics chip use"
    m.apply(.task(TaskEvent(chat: 3, message: 6, state: .failed, why: over, tokens: nil)))
    #expect(m.problemAction() == nil, "over the graphics chip's limit there's no Load Anyway")
    m.apply(.task(TaskEvent(chat: 3, message: 7, state: .failed, why: why, tokens: nil)))
    m.apply(.error(ErrorEvent(code: "disk", text: "the disk is full", chat: nil)))
    #expect(m.problemAction() == nil, "another problem in its place isn't one Load Anyway fixes")
}

@MainActor @Test func pickingAModelThatWontFitAsksBeforeItsTaken() {
    let core = FakeCore()
    var fit = ModelFit(fit: "too_big", why: "needs about 17.1 GB, 11.2 GB can be freed")
    core.answer = { a in if case .modelFit = a { .success(.fit(fit)) } else { .success(.done) } }
    let m = model(core)
    let sets = { core.asked.filter { if case .chatSet = $0 { true } else { false } } }
    m.open(.chat(3))
    m.choose(model: "qwen4")
    #expect(m.notFitting?.model == "qwen4" && sets().isEmpty, "asked first; the chat keeps its model meanwhile")
    #expect(ModelMenu.notFittingText(m.notFitting!.fit).contains("needs about 17.1 GB"))
    m.notFitting = nil  // Cancel
    #expect(sets().isEmpty)
    m.choose(model: "qwen4")
    m.take("qwen4", anyway: true)  // Load Anyway
    #expect(sets() == [.chatSet(chat: 3, model: "qwen4", anyway: true)] && m.notFitting == nil)
    fit = ModelFit(fit: "low", why: nil)
    m.choose(model: "gemma")
    #expect(sets().last == .chatSet(chat: 3, model: "gemma"), "one that fits is taken at once, without anyway")
    fit = ModelFit(fit: "over_gpu", why: "needs about 25.0 GB, more than the 21.3 GB macOS lets the graphics chip use")
    m.choose(model: "huge")
    #expect(m.notFitting?.fit.fit == "over_gpu" && sets().count == 2, "never taken")
    m.open(.new)
    fit = ModelFit(fit: "too_big", why: "needs about 17.1 GB, 11.2 GB can be freed")
    m.choose(model: "qwen4")
    m.take("qwen4", anyway: true)
    m.drafts[.new] = "hi"
    m.send()
    let creates = core.asked.filter { if case .chatCreate = $0 { true } else { false } }
    #expect(creates == [.chatCreate(text: "hi", model: "qwen4", anyway: true)], "New's first task loads it anyway")
}

@MainActor @Test func aRefusedAskSaysWhy() {
    let core = FakeCore()
    core.answer = { _ in .failure(Problem(code: "failed", text: "no such chat")) }
    let m = model(core)
    m.open(.chat(9))
    #expect(m.problem == "no such chat")
}

@MainActor @Test func stopAsksTheCoreToStopThatTask() {
    let core = FakeCore()
    let m = model(core)
    m.stop(message: 12)
    #expect(core.asked == [.taskStop(message: 12)])
}

@MainActor @Test func memoryAndContextAreKeptForTheCardAndRing() {
    let m = model(FakeCore())
    let mem = MemoryEvent(pressure: .warn, free: 1, swap: 2, engine: 3, swapGrowing: true)
    m.apply(.memory(mem))
    let parts = ContextParts(app: 1, notes: 0, messages: 2, files: 0, output: 0)
    m.apply(.context(ContextEvent(chat: 4, used: 3, limit: 10, estimated: false, parts: parts)))
    #expect(m.memory == mem)
    #expect(m.context[4]?.used == 3)
    #expect(m.context[5] == nil)
}

/// A chat whose task works: message 10 is yours and still running.
@MainActor private func working(_ core: FakeCore) -> AppModel {
    core.answer = { a in
        switch a {
        case .chatOpen: .success(.messages([msg(10, .user, "fix it", .working)], more: false))
        case .taskSteer(_, _, let steer): .success(.steered(steer: steer ?? 3))
        default: .success(.done)
        }
    }
    let m = model(core)
    m.open(.chat(4))
    return m
}

@MainActor @Test func typingWhileATaskWorksSteersItAndItWaits() {
    let core = FakeCore()
    let m = working(core)
    m.drafts[.chat(4)] = "Use tabs"
    m.send()
    #expect(core.asked.last == .taskSteer(chat: 4, text: "Use tabs"))
    #expect(!core.asked.contains { if case .chatSend = $0 { true } else { false } }, "not a new task")
    #expect(m.steers[4] == [AppModel.Steer(id: 3, text: "Use tabs")])
    #expect(m.drafts[.chat(4)] == nil)
}

@MainActor @Test func aWaitingSteerCanBeEditedAndDeleted() {
    let core = FakeCore()
    let m = working(core)
    m.drafts[.chat(4)] = "Use tabs"
    m.send()
    m.editSteer(3, in: 4)
    #expect(m.drafts[.chat(4)] == "Use tabs")
    m.drafts[.chat(4)] = "Use four spaces"
    m.send()
    #expect(core.asked.last == .taskSteer(chat: 4, text: "Use four spaces", steer: 3))
    #expect(m.steers[4] == [AppModel.Steer(id: 3, text: "Use four spaces")])
    m.deleteSteer(3, in: 4)
    #expect(core.asked.last == .taskUnsteer(steer: 3))
    #expect(m.steers[4]?.isEmpty == true)
}

@MainActor @Test func aReadSteerMovesIntoTheReplyAndAWaitingApprovalStillGetsAMessage() {
    let core = FakeCore()
    let m = working(core)
    m.drafts[.chat(4)] = "Use tabs"
    m.send()
    m.apply(.steer(SteerEvent(chat: 4, steer: 3, saved: 12, state: .done)))
    #expect(m.steers[4]?.isEmpty == true)
    #expect(m.live[10]?.read == [AppModel.Read(id: 12, text: "Use tabs", after: 0)])
    let ask = AskEvent(
        chat: 4, message: 10, approval: "a", kind: "command", fingerprint: "f",
        shows: Shows(what: "Run make", detail: nil, risk: nil, always: false))
    m.apply(.ask(ask))
    m.drafts[.chat(4)] = "no"
    m.send()
    #expect(core.asked.contains(.chatSend(chat: 4, text: "no")), "the approval is denied by a message")
}

@MainActor @Test func anUpdatedEngineIsOfferedAndOnlyTakenWhenYouConfirm() {
    let core = FakeCore()
    let m = model(core)
    let v2 = String(repeating: "b", count: 64)
    m.settings = ["engine_program": "/u/bin/llama-server", "engine_newer": v2]
    m.noticeEngine()
    #expect(m.problem == AppModel.engineNotice && m.problemAction() == "Update…")
    #expect(core.asked.isEmpty, "offered, not taken")
    m.fixProblem()
    #expect(m.confirmingEngine && core.asked.isEmpty, "Update… asks first")
    m.updateEngine()
    #expect(core.asked.first == .settingsSet(key: "engine_program", value: "/u/bin/llama-server"))
    #expect(m.problem == nil)
    core.asked = []
    m.noticeEngine()
    m.dismissProblem()
    #expect(core.asked.first == .settingsSet(key: "engine_skipped", value: v2), "Not now remembers this version")
    m.settings["engine_newer"] = ""
    m.noticeEngine()
    #expect(m.problem == nil, "nothing newer, no notice")
}

@MainActor @Test func theBuiltInEngineIsNamedAndYoursIsUsedUntilYouGoBack() {
    let core = FakeCore()
    let m = model(core)
    m.settings = ["engine_program": "", "engine_built_in": ""]
    #expect(m.engineText == "Not chosen" && !m.canUseBuiltIn, "a build without one")
    m.settings["engine_built_in"] = "llama.cpp 13880"
    #expect(m.engineText == "Built in (llama.cpp 13880)" && !m.canUseBuiltIn, "already in use")
    m.settings["engine_program"] = "/u/bin/llama-server"
    #expect(m.engineText == "/u/bin/llama-server" && m.canUseBuiltIn)
    #expect(core.asked.isEmpty, "nothing is swapped by itself")
    m.useBuiltIn()
    #expect(core.asked.first == .settingsSet(key: "engine_program", value: ""))
}

@MainActor @Test func aMemoryWarningGoesWhenYouSwitchScreens() {
    let core = FakeCore()
    core.answer = { a in
        if case .modelFit = a {
            .success(.fit(ModelFit(fit: "too_big", why: "needs about 17.6 GB")))
        } else {
            .success(.done)
        }
    }
    let m = model(core)
    m.open(.chat(3))
    m.choose(model: "qwen4")
    #expect(m.notFitting?.model == "qwen4")
    m.open(.new)
    #expect(m.notFitting == nil, "a warning belongs to the screen it was asked on")
}

@MainActor @Test func aSidebarClickKeepsTheKeyboardAndTypingThereGoesToTheBox() {
    let m = model(FakeCore())
    m.wantsBox = false
    m.open(.chat(3), fromSidebar: true)
    #expect(!m.wantsBox, "picked in the sidebar: the keyboard stays there")
    #expect(m.typeIntoBox("h") && m.wantsBox && m.typedAhead == "h", "a letter moves it to the box, letter and all")
    m.wantsBox = false
    m.open(.new)
    #expect(m.wantsBox, "opened another way: the box takes it")
    m.open(.mission, fromSidebar: true)
    #expect(!m.typeIntoBox("x"), "Mission Control has no box")
    #expect(!m.typeIntoBox("\u{7F}"), "nor do keys that aren't letters")
}

@MainActor @Test func eachProjectsArrowOpensOnlyThatProjectAndIsKept() {
    let defaults = UserDefaults(suiteName: "open-\(UUID())")!
    let m = model(FakeCore())
    m.openProjects = []
    m.setOpen(1, true, defaults: defaults)
    m.setOpen(3, true, defaults: defaults)
    #expect(m.openProjects == [1, 3], "opening one doesn't close another")
    m.setOpen(1, false, defaults: defaults)
    #expect(m.openProjects == [3], "closing one leaves the other open")
    #expect(AppModel.savedOpen(defaults) == [3], "kept for the next launch")
}

@Test func theOneTitleBarShowsTheChatsTitleNotTheAppsName() {
    let chats = [chat(7, updated: 1)]
    #expect(MainView.title(of: .chat(7), chats: chats) == "c7")
    #expect(MainView.title(of: .new, chats: chats) == "New chat")
    #expect(MainView.title(of: .mission, chats: chats) == "Mission Control")
    #expect(MainView.title(of: .chat(8), chats: chats) == "")
}

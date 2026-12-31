import AppKit
import SwiftUI
import Testing

@testable import Localsmith

/// 31 Dec: the line under the box named a model whether or not it was loaded, and that it didn't
/// fit came only after sending. Models and fits are what each test says.
private final class Core: Asking {
    var asked: [Ask] = []
    var models: [ModelInfo] = []
    var fits: [String: ModelFit] = [:]
    var chat = ChatSummary(chat: 1, title: "a", model: "q4", effort: nil, state: .done, updated: 1)
    var messages: [Message] = []

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .modelList: done(.success(.models(models)))
        case .settingsGet: done(.success(.settings(["default_model": "q4", "default_effort": "low"])))
        case .chatList: done(.success(.chats([chat])))
        case .chatOpen: done(.success(.messages(messages.reversed(), more: false)))
        case .chatSend: done(.success(.sent(message: 9)))
        case .modelFit(let m): done(.success(.fit(fits[m] ?? ModelFit(fit: "loads", why: nil))))
        default: done(.success(.done))
        }
    }

    var fitAsks: Int { asked.filter { if case .modelFit = $0 { true } else { false } }.count }
}

private let tooBig = ModelFit(fit: "too_big", why: "needs about 16.2 GB, 7.6 GB can be freed")
private let memory = Event.memory(MemoryEvent(pressure: .normal, free: 1, swap: 0, engine: 0, swapGrowing: false))

private func timed(_ m: ModelInfo, _ ms: UInt64?) -> ModelInfo {
    var m = m
    m.loadMs = ms
    return m
}

/// In chat 1, on Qwen 4, with Inkling and an untested model beside it, and a clock you move.
@MainActor private func opened(
    loaded: Bool = false, fits: [String: ModelFit] = [:], messages: [Message] = []
) -> (AppModel, Core, (TimeInterval) -> Void) {
    let core = Core()
    core.models = [
        timed(info("q4", "Qwen 4 35B", efforts: [.low], loaded: loaded, checked: (26, 30)), 19_960),
        info("ink", "Inkling 2 Mini", checked: (25, 30)), info("odd", "Odd"),
    ]
    (core.fits, core.messages) = (fits, messages)
    let m = AppModel(link: core)
    var at = Date(timeIntervalSince1970: 1000)
    m.now = { at }
    m.coreStarted()
    m.refresh()
    m.loadModels()
    m.open(.chat(1))
    return (m, core, { at = at.addingTimeInterval($0) })
}

private func failed(_ why: String) -> Message {
    Message(message: 5, role: .user, text: "hey", thinking: nil, state: .failed, model: nil, time: 1, why: why)
}

@MainActor @Test func theLineSaysWhetherTheModelIsLoadedAndWhatSendingDoes() {
    let (ready, asks, _) = opened(loaded: true)
    #expect(ready.loadState() == .loaded && LoadState.loaded.words == nil, "ready: only its name")
    #expect(asks.fitAsks == 0, "a loaded model isn't asked about")
    let (m, core, _) = opened()
    #expect(m.loadState().words == "loads when you send, about 20 s")
    core.chat = ChatSummary(chat: 1, title: "a", model: "q4", effort: nil, state: .loading, updated: 1)
    m.refresh()
    #expect(m.loadState().words == "loading, about 20 s")
    core.chat = ChatSummary(chat: 1, title: "a", model: "gone", effort: nil, state: .done, updated: 1)
    m.refresh()
    #expect(m.loadState() == .missing)
    #expect(AppModel(link: core).loadState() == .unknown, "nothing is claimed before the models are listed")
    #expect(
        [nil, 400, 7_400, 14_960, 26_900].map(LoadState.about) == [
            "", ", about 1 s", ", about 7 s", ", about 15 s", ", about 25 s",
        ])
}

@MainActor @Test func aModelWithNoRoomIsWarnedAboutBeforeYouSend() {
    let (m, core, wait) = opened(fits: ["q4": tooBig, "ink": tooBig])
    #expect(m.loadState().words == "not enough memory")
    #expect(m.roomNote?.model == "q4" && m.roomNote?.instead == nil, "Inkling doesn't fit either; Odd isn't tested")
    #expect(RoomNote.words(tooBig).contains("needs about 16.2 GB, 7.6 GB can be freed"))
    #expect(!core.asked.contains { if case .chatSend = $0 { true } else { false } }, "nothing was sent")
    core.fits["ink"] = ModelFit(fit: "low", why: nil)
    wait(4)
    m.apply(memory)
    #expect(m.roomNote?.instead == nil, "asked at most every 5 seconds")
    wait(1)
    m.apply(memory)
    #expect(m.roomNote?.instead == "ink", "a tested model that fits is offered")
    core.fits["q4"] = nil  // you closed some apps
    wait(5)
    m.apply(memory)
    #expect(m.roomNote != nil, "once could be a flicker")
    wait(5)
    m.apply(memory)
    #expect(m.roomNote == nil && m.loadState().words == "loads when you send, about 20 s")
}

@MainActor @Test func loadAnywayIsForTheNextMessageOnly() {
    let (m, core, _) = opened(fits: ["q4": tooBig])
    m.take("q4", anyway: true)
    #expect(core.asked.contains(.chatSet(chat: 1, model: "q4", effort: .low, anyway: true)))
    #expect(m.loadState() == .anyway && m.roomNote == nil, "you've answered")
    m.drafts[.chat(1)] = "hey"
    m.send()
    #expect(m.anywayChats.isEmpty)
    m.take("q4", anyway: true)
    m.resume(1)
    #expect(m.anywayChats.isEmpty, "Continue is a message too")
    m.open(.new)
    #expect(m.loadState() != .anyway, "nor for another chat")
}

@MainActor @Test func aFailureIsSaidOnceWithItsFixBesideIt() {
    let why = "it doesn't fit: needs about 16.2 GB, 7.6 GB can be freed"
    let (m, core, _) = opened(fits: ["q4": tooBig, "ink": tooBig], messages: [failed(why)])
    m.apply(.task(TaskEvent(chat: 1, message: 5, state: .failed, why: why, tokens: nil)))
    #expect(m.problem == nil && m.roomNote == nil, "only under the message")
    let row = { (fits: Bool) in
        ChatRow.build([failed(why)], live: [:], names: [:], fitsNow: fits).contains(
            .state(id: 5, text: "Failed: \(why)", problem: true, fix: fits ? "Try Again" : "Load Anyway"))
    }
    #expect(row(false) && row(true))
    m.fixFailure("Load Anyway", in: 1)
    m.fixFailure("Try Again", in: 1)
    let sends = core.asked.filter { if case .chatSend = $0 { true } else { false } }
    #expect(sends == [.chatSend(chat: 1, text: "Continue", anyway: true), .chatSend(chat: 1, text: "Continue")])
    #expect(ChatRow.fix("choose llama.cpp's llama-server first", fitsNow: true) == "Choose llama-server…")
    #expect(ChatRow.fix("it can't load on this Mac: too big", fitsNow: false) == nil)
    #expect(ChatRow.fix("the reply was cut", fitsNow: true) == nil)
    let older = ChatRow.build([failed(why), failed("x")], live: [:], names: [:])
    #expect(older.contains(.state(id: 5, text: "Failed: \(why)", problem: true)), "no button on an older one")

    m.open(.new)
    m.apply(.task(TaskEvent(chat: 1, message: 5, state: .failed, why: why, tokens: nil)))
    #expect(m.problem == why, "in another chat, the bar says it")
    m.open(.chat(1))
    #expect(m.problem == nil, "and it goes once you're there")
}

@MainActor @Test(arguments: [380.0, 900.0]) func theModelLineFitsBesideAPanelWhateverItSays(_ width: Double) {
    let (m, _, _) = opened(fits: ["q4": tooBig])
    let row = NSHostingController(rootView: ModelMenu(model: m).environment(\.zoom, 1))
    #expect(row.sizeThatFits(in: CGSize(width: width - 200, height: 100)).width <= width - 200)
}

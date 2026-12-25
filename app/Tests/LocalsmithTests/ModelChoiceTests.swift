import Testing

@testable import Localsmith

func info(
    _ model: String, _ name: String, engine: EngineKind = .llama, efforts: [Effort] = [], loaded: Bool = false,
    checked: (UInt32, UInt32)? = nil, fits: Bool = true, recommended: Bool = false, context: UInt32 = 1
) -> ModelInfo {
    ModelInfo(
        model: model, name: name, build: "", engine: engine, size: 1, context: context, efforts: efforts,
        loaded: loaded,
        checked: checked.map { Checked(passed: $0.0, of: $0.1) }, fits: fits, recommended: recommended)
}

private final class Core: Asking {
    var asked: [Ask] = []
    var chats: [ChatSummary] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .modelList:
            done(
                .success(
                    .models([
                        info("ink", "Inkling", efforts: [.low, .medium, .high], loaded: true),
                        info("gem", "Gemma", engine: .ollama, efforts: [.off, .on]),
                        info("plain", "Plain", engine: .ollama),
                    ])))
        case .settingsGet: done(.success(.settings(["default_model": "ink", "default_effort": "medium"])))
        case .chatList: done(.success(.chats(chats)))
        default: done(.success(.done))
        }
    }
}

@MainActor
private func ready() -> (AppModel, Core) {
    let core = Core()
    let m = AppModel(link: core)
    m.coreStarted()
    m.loadModels()
    return (m, core)
}

@MainActor @Test func newUsesTheDefaultsUntilYouChoose() {
    let (m, _) = ready()
    #expect(m.current.model == "ink")
    #expect(m.shownEffort() == .medium)
    m.choose(model: "gem")
    #expect(m.current.model == "gem")
    #expect(m.shownEffort() == .off)  // medium isn't one of Gemma's
}

@MainActor @Test func aModelWithoutEffortHidesIt() {
    let (m, _) = ready()
    m.choose(model: "plain")
    #expect(m.efforts("plain").isEmpty)
    #expect(m.shownEffort() == nil)
}

@MainActor @Test func choosingInAChatTellsTheCore() {
    let (m, core) = ready()
    core.chats = [ChatSummary(chat: 3, title: "t", model: "ink", effort: .high, state: .done, updated: 1)]
    m.refresh()
    m.screen = .chat(3)
    #expect(m.shownEffort() == .high)
    m.choose(model: "gem")
    #expect(core.asked.contains(.chatSet(chat: 3, model: "gem", effort: .off)))
    m.choose(effort: .on)
    #expect(core.asked.contains(.chatSet(chat: 3, effort: .on)))
    #expect(m.newModel == nil)
}

@MainActor @Test func anotherWorkingChatMeansLoadsWhenYouSend() {
    let (m, core) = ready()
    core.chats = [ChatSummary(chat: 1, title: "t", model: "ink", effort: nil, state: .working, updated: 1)]
    m.refresh()
    #expect(m.busyElsewhere)
    m.screen = .chat(1)
    #expect(!m.busyElsewhere)
}

@MainActor @Test func namesComeFromTheModelList() {
    let (m, _) = ready()
    #expect(m.name("gem") == "Gemma")
    #expect(m.name("gone") == "gone")
}

@MainActor @Test func unloadAsksTheCoreThenRereadsTheList() {
    let (m, core) = ready()
    core.asked = []
    m.unload()
    #expect(core.asked.first == .modelUnload)
    #expect(core.asked.contains(.modelList))
}

@MainActor @Test func aSettingIsSavedThenReadBack() {
    let (m, core) = ready()
    core.asked = []
    m.set("default_model", "gem")
    #expect(core.asked.first == .settingsSet(key: "default_model", value: "gem"))
    #expect(core.asked.contains(.settingsGet))
}

@MainActor @Test func f4HidingTheWindowStopsMemoryReadingsAndShowingStartsThem() {
    let (m, core) = ready()
    core.asked = []
    m.windowShown(true)
    #expect(core.asked.isEmpty, "already on: nothing to say")
    m.windowShown(false)
    m.windowShown(false)
    m.windowShown(true)
    #expect(core.asked == [.memoryWatch(on: false), .memoryWatch(on: true)])
}

@MainActor @Test func aWindowHiddenBeforeTheCoreStartsWaitsForIt() {
    let core = Core()
    let m = AppModel(link: nil)
    m.attach(core)
    m.windowShown(false)
    #expect(core.asked.isEmpty, "nothing is sent before the core runs")
    #expect(m.problem == nil, "no \"The core isn't running\"")
    m.coreStarted()
    #expect(core.asked == [.memoryWatch(on: false)], "told once it runs")
    m.coreStopped()
    m.windowShown(true)
    #expect(core.asked == [.memoryWatch(on: false)])
    m.coreStarted()
    #expect(core.asked == [.memoryWatch(on: false)], "a restarted core reads memory already")
}

@MainActor @Test func asksMadeWhileTheCoreStartsAreSentOnceItRuns() {
    let core = Core()
    let m = AppModel(link: nil)
    m.loadModels()
    #expect(m.problem == nil, "no \"The core isn't running\" while it starts")
    m.attach(core)
    #expect(core.asked.isEmpty)
    m.coreStarted()
    #expect(core.asked == [.modelList, .settingsGet], "sent in order once it runs")
    #expect(m.current.model == "ink", "and their answers used")
    m.coreStopped()
    m.loadModels()
    #expect(m.problem == "The core isn't running.", "a core that stopped later is said")
}

@Test @MainActor
func buildsOfOneModelShareARowAndReadyModelsComeFirstBestProvenFirst() {
    let m = AppModel(link: Core())
    m.models = [
        info("q4-other", "Qwen 4 35B"),
        info("muse", "Muse 30B", checked: (3, 3)),
        info("coder", "Coder 30B", checked: (5, 30)),
        info("q4", "Qwen 4 35B", checked: (28, 30), recommended: true),
        info("big", "Big 70B", checked: (10, 10), fits: false),
        info("new", "New 8B"),
    ]
    let (ready, more) = m.groups()
    #expect(ready.map(\.name) == ["Qwen 4 35B", "Muse 30B"])
    #expect(more.map(\.name) == ["Coder 30B", "Big 70B", "New 8B"], "weak, too big and unchecked")
    #expect(ready[0].builds.map(\.model) == ["q4-other", "q4"])
    #expect(ready[0].pick(current: "").model == "q4", "the best ready build")
    #expect(ready[0].pick(current: "q4-other").model == "q4-other", "the build in use stays")
    #expect(ModelMenu.detail(info("c", "C", checked: (5, 30))).hasPrefix("Passed 5 of 30 test tasks · not recommended"))
    #expect(ModelMenu.detail(info("n", "N")).hasPrefix("Not checked yet"))
    #expect(ModelMenu.detail(info("b", "B", fits: false)).hasPrefix("Too big"))
}

/// A chat on "ink", 32k, that has used `used` tokens; "small" takes 8k and "big" 64k.
@MainActor private func longChat(_ used: UInt32) -> (AppModel, Core) {
    let (m, core) = ready()
    core.chats = [ChatSummary(chat: 1, title: "t", model: "ink", effort: nil, state: .done, updated: 1)]
    m.refresh()
    m.open(.chat(1))
    m.models = [
        info("ink", "Inkling", context: 32_768), info("small", "Small", context: 8192),
        info("big", "Big", context: 65_536),
    ]
    let parts = ContextParts(app: 1000, notes: 0, messages: used - 1000, files: 0, output: 0)
    m.apply(.context(ContextEvent(chat: 1, used: used, limit: 32_768, estimated: false, parts: parts)))
    core.asked = []
    return (m, core)
}

@MainActor @Test func aChatTooLongForASmallerModelAsksBeforeSwitching() {
    let (m, core) = longChat(20_000)
    m.choose(model: "small")
    #expect(m.notFitting?.fit.fit == ModelFit.tooLong && core.asked.isEmpty, "asked first, nothing changed")
    #expect(ModelMenu.notFittingText(m.notFitting!.fit).contains("about 20k tokens, and this model takes 8k"))
    m.notFitting = nil  // Cancel
    #expect(core.asked.isEmpty)
    m.choose(model: "small", shorten: true)  // Summarise and Switch
    #expect(core.asked.contains(.modelFit(model: "small")), "memory is still checked")
    #expect(core.asked.contains(.chatSet(chat: 1, model: "small")) && m.notFitting == nil)
}

@MainActor @Test func aChatThatFitsOrABiggerModelSwitchesAtOnce() {
    for (used, to) in [(UInt32(3000), "small"), (30_000, "big")] {
        let (m, core) = longChat(used)
        m.choose(model: to)
        #expect(m.notFitting == nil && core.asked.contains(.chatSet(chat: 1, model: to)), "\(used) to \(to)")
    }
    let (m, _) = longChat(4097)
    m.choose(model: "small")
    #expect(m.notFitting != nil, "no room for a whole reply")
}

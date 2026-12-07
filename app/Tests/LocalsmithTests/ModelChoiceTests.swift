import Testing

@testable import Localsmith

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
                        ModelInfo(
                            model: "ink", name: "Inkling", engine: .llama, size: 1, context: 1,
                            efforts: [.low, .medium, .high], loaded: true),
                        ModelInfo(
                            model: "gem", name: "Gemma", engine: .ollama, size: 1, context: 1, efforts: [.off, .on],
                            loaded: false),
                        ModelInfo(
                            model: "plain", name: "Plain", engine: .ollama, size: 1, context: 1, efforts: [],
                            loaded: false),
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

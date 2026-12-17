import Testing

@testable import Localsmith

/// A core that keeps one project's secret names, refusing any name with a slash as the real one does.
private final class Core: Asking {
    var asked: [Ask] = []
    var secrets: [String] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList:
            let p = ProjectInfo(
                project: 7, name: "shop", path: "/x/shop", missing: false, env: false, notes: .off, secrets: secrets)
            done(.success(.chats([], projects: [p])))
        case .projectSet(_, _, _, let list?, _):
            if let bad = list.first(where: { $0.contains("/") }) {
                done(.failure(Problem(code: "bad_ask", text: "\"\(bad)\" can't be a secret name")))
            } else {
                secrets = list
                done(.success(.done))
            }
        default: done(.success(.done))
        }
    }
}

@MainActor private func setUp(_ secrets: [String] = []) -> (Core, AppModel) {
    let core = Core()
    core.secrets = secrets
    let m = AppModel(link: core)
    m.refresh()
    return (core, m)
}

@MainActor @Test func addingSendsTheWholeListAndShowsWhatTheCoreKept() {
    let (core, m) = setUp(["prod.json"])
    var cleared = false
    m.addSecret("  *.vault ", to: 7) { cleared = true }
    #expect(core.asked.contains(.projectSet(project: 7, secrets: ["prod.json", "*.vault"])))
    #expect(m.project(7)?.secrets == ["prod.json", "*.vault"], "read back after")
    #expect(cleared && m.secretsProblem == nil)
}

@MainActor @Test func removingSendsTheListWithoutIt() {
    let (core, m) = setUp(["prod.json", "*.vault"])
    m.removeSecret("prod.json", from: 7)
    #expect(core.asked.last { $0.name == "project.set" } == .projectSet(project: 7, secrets: ["*.vault"]))
    #expect(m.project(7)?.secrets == ["*.vault"])
}

@MainActor @Test func blankAndRepeatedNamesSendNothing() {
    let (core, m) = setUp(["prod.json"])
    m.addSecret("   ", to: 7)
    #expect(m.secretsProblem == nil)
    m.addSecret("PROD.json", to: 7)
    #expect(m.secretsProblem == "PROD.json is already a secret name.")
    m.removeSecret("other", from: 7)
    #expect(!core.asked.contains { $0.name == "project.set" })
}

@MainActor @Test func aRefusalShowsTheCoresWordsHereAndKeepsYourText() {
    let (core, m) = setUp(["prod.json"])
    var cleared = false
    m.addSecret("a/b", to: 7) { cleared = true }
    #expect(m.secretsProblem == "\"a/b\" can't be a secret name")
    #expect(m.problem == nil, "not the window-wide problem line")
    #expect(!cleared && m.project(7)?.secrets == ["prod.json"])
    m.addSecret("ok.key", to: 7)
    #expect(m.secretsProblem == nil, "the next change clears it")
    #expect(core.secrets == ["prod.json", "ok.key"])
}

import Foundation
import Testing

@testable import Localsmith

/// A core that keeps one project's `.env` switch and saved rules, as the real one does.
private final class Core: Asking {
    var asked: [Ask] = []
    var p = ProjectInfo(
        project: 7, name: "shop", path: "/x/shop", missing: false, env: false, notes: .off,
        rules: [SavedRule(command: "make test", used: 0), SavedRule(command: "make lint", used: 0)])
    var busy = false

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList: done(.success(.chats([], projects: [p])))
        case .projectEnv where busy:
            done(.failure(Problem(code: "failed", text: "A task in this project hasn't finished; stop it first")))
        case .projectEnv(_, let on):
            set(env: on, left: !on, rules: p.rules)
            done(.success(.done))
        case .projectEnvConfirm:
            set(env: p.env, left: false, rules: p.rules)
            done(.success(.done))
        case .projectForget(_, let command):
            set(env: p.env, left: p.envLeft, rules: p.rules.filter { $0.command != command })
            done(.success(.done))
        default: done(.success(.done))
        }
    }

    private func set(env: Bool, left: Bool, rules: [SavedRule]) {
        p = ProjectInfo(
            project: 7, name: "shop", path: "/x/shop", missing: false, env: env, notes: .off, envLeft: left,
            rules: rules)
    }
}

@MainActor private func setUp() -> (Core, AppModel) {
    let core = Core()
    let m = AppModel(link: core)
    m.refresh()
    return (core, m)
}

@MainActor @Test func theEnvSwitchGoesOnOffAndIsConfirmedInTurn() {
    let (core, m) = setUp()
    m.setEnv(7, on: true)
    #expect(m.project(7)?.env == true && m.project(7)?.envLeft == false)
    var warned = false
    m.setEnv(7, on: false) { warned = true }
    #expect(warned && m.project(7)?.env == false && m.project(7)?.envLeft == true, "off, with the warning to come")
    m.confirmEnvLeft(7)
    #expect(m.project(7)?.envLeft == false)
    #expect(core.asked.filter { $0.name == "project.set" }.count == 3)
}

@MainActor @Test func aRefusedSwitchSaysWhyAndShowsNoWarning() {
    let (core, m) = setUp()
    core.busy = true
    var warned = false
    m.setEnv(7, on: false) { warned = true }
    #expect(!warned && m.problem?.contains("hasn't finished") == true)
    core.busy = false
    m.setEnv(7, on: true)
    #expect(m.problem == nil && m.project(7)?.env == true, "the old reason goes once it works")
}

@MainActor @Test func theEnvSheetSaysBrowsingStopsAndTheSafeAnswerKeepsItOff() {
    let (core, _) = setUp()
    let on = EnvAsk(core.p, left: false)
    #expect(on.points.contains { $0.contains("Browsing is switched off for every chat") })
    #expect((on.yes, on.no) == ("Turn On", "Keep Off"))
    let left = EnvAsk(core.p, left: true)
    #expect(left.points.contains { $0.contains("copied a value") } && left.no == "Not Now")
    #expect(on.id != left.id, "one sheet can follow the other")
}

@MainActor @Test func removingASavedRuleAsksForExactlyThatCommand() {
    let (core, m) = setUp()
    m.forget("make test", in: 7)
    #expect(core.asked.contains(.projectForget(project: 7, command: "make test")))
    #expect(m.project(7)?.rules.map(\.command) == ["make lint"])
}

@MainActor @Test func aSavedRuleSaysWhenItWasUsedAndWhenItGoes() {
    let now = Date(timeIntervalSince1970: 100 * 86_400)
    let used = { (days: UInt64) in SavedRules.used(SavedRule(command: "x", used: (100 - days) * 86_400), now: now) }
    #expect(used(0) == "Used today · expires in 30 days if unused")
    #expect(used(1) == "Used yesterday · expires in 29 days if unused")
    #expect(used(29) == "Used 29 days ago · expires in 1 day if unused")
}

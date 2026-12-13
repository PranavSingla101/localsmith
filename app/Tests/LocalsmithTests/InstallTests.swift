import Foundation
import Testing

@testable import Localsmith

/// A core that answers Check with `facts` (or refuses it), keeps tool folders, and keeps what
/// it was asked.
private final class Core: Asking {
    var asked: [Ask] = []
    var facts: [PackageFacts] = []
    var refuse: String?
    var folders = ""
    var held: CoreLink.Done?
    var hold = false
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .installCheck:
            if hold {
                held = done
            } else if let refuse {
                done(.failure(Problem(code: "bad_ask", text: refuse)))
            } else {
                done(.success(.checked(facts)))
            }
        case .settingsSet("tool_folders", let v):
            if v.contains("Documents") {
                done(.failure(Problem(code: "bad_ask", text: "it holds your own files or keys")))
            } else {
                folders = v
                done(.success(.done))
            }
        case .settingsGet: done(.success(.settings(["tool_folders": folders])))
        default: done(.success(.done))
        }
    }
}

private let start = Date(timeIntervalSince1970: 1_796_342_400)
private let zod = InstallPackage(name: "zod", version: "4.1.0")

private func card(approval: String = "m4N2") -> AskEvent {
    AskEvent(
        chat: 12, message: 322, approval: approval, kind: "install", fingerprint: "f19b",
        shows: Shows(
            what: "Install with npm install --save-exact --ignore-scripts 'zod@4.1.0'",
            detail: "Why, in the model's words (unverified): Validate form input",
            risk: "uses the internet, for this command only", always: false,
            install: InstallShown(tool: "npm", packages: [zod], files: ["package.json", "package-lock.json"])))
}

private func clean(_ name: String = "zod", ageDays: Int64 = 210) -> PackageFacts {
    PackageFacts(
        name: name, version: "4.1.0", ageDays: ageDays, licence: "MIT", problems: [], script: false, warnings: [])
}

@MainActor private func waiting(_ core: Core = Core()) -> (AppModel, Core, (TimeInterval) -> Void) {
    let model = AppModel(link: core)
    var at = start
    model.now = { at }
    model.apply(.ask(card()))
    return (model, core, { at = start.addingTimeInterval($0) })
}

@MainActor @Test func beforeCheckTheCardSaysNotCheckedAndRunWithoutChecking() {
    let (model, core, _) = waiting()
    let c = model.approvals[12]!
    #expect(c.install?.tool == "npm" && c.title == "Install 1 package")
    #expect(c.command == "npm install --save-exact --ignore-scripts 'zod@4.1.0'", "Copy gives the command alone")
    #expect(c.auditLines == [Approval.Line(text: "Not checked", warn: true)])
    #expect(c.runLabel == "Run without checking" && c.checkLabel == "Check")
    #expect(!c.runRed && core.asked.isEmpty, "nothing is fetched until you press Check")
}

@MainActor @Test func checkAsksForTheCardsOwnPackagesAndShowsTheFacts() {
    let core = Core()
    core.facts = [clean()]
    let (model, _, _) = waiting(core)
    model.check(in: 12)
    #expect(core.asked == [.installCheck(tool: "npm", packages: [zod])])
    let c = model.approvals[12]!
    #expect(
        c.auditLines == [
            Approval.Line(text: "✓ 7 months old · MIT"), Approval.Line(text: "✓ No install script"),
            Approval.Line(text: "✓ No listed security problems"),
        ])
    #expect(c.runLabel == "Run" && c.checkLabel == "Check again" && !c.runRed)
}

@MainActor @Test func unknownFactsAndWarningsAreAmberNeverSafe() {
    let unknown = PackageFacts(
        name: "zod", version: "4.1.0", ageDays: 3, licence: nil, problems: nil, script: true,
        warnings: ["only 3 days old", "licence unknown"])
    let lines = Approval.lines(for: unknown, named: false)
    #expect(lines.first == Approval.Line(text: "· 3 days old · Licence unknown"), "no tick with a warning")
    #expect(!lines.contains { $0.text.hasPrefix("✓") })
    #expect(lines.contains(Approval.Line(text: "▲ Has an install script; it stays off", warn: true)))
    #expect(lines.contains(Approval.Line(text: "Security problems unknown", warn: true)))
    #expect(lines.contains(Approval.Line(text: "▲ only 3 days old", warn: true)))
}

@MainActor @Test func aListedSecurityProblemMakesRunRed() {
    let core = Core()
    let bad = PackageFacts(
        name: "zod", version: "4.1.0", ageDays: 210, licence: "MIT", problems: ["GHSA-xxxx-1"], script: false,
        warnings: ["a listed security problem"])
    core.facts = [bad, clean("left-pad")]
    let (model, _, _) = waiting(core)
    model.check(in: 12)
    let c = model.approvals[12]!
    #expect(c.runRed)
    #expect(c.auditLines.contains(Approval.Line(text: "▲ Listed security problems: GHSA-xxxx-1", bad: true)))
    #expect(c.auditLines.contains(Approval.Line(text: "✓ left-pad@4.1.0: 7 months old · MIT")), "named when several")
}

@MainActor @Test func runIsAnOrdinaryAllowUnderThePanelsRules() {
    let (model, core, wait) = waiting()
    wait(0.5)
    model.answer(.allow, in: 12)
    #expect(core.asked.isEmpty, "Run sleeps for 0.8 s like Allow")
    model.press(.commandReturn, in: 12)
    wait(2)
    model.press(.commandReturn, in: 12)
    #expect(core.asked.isEmpty, "no key runs an install: it always carries a risk")
    model.answer(.always, in: 12)
    #expect(core.asked.isEmpty, "never always-allow")
    model.answer(.allow, in: 12)
    #expect(core.asked == [.answer(approval: "m4N2", fingerprint: "f19b", say: .allow)])
}

@MainActor @Test func aFailedOrLateCheckTouchesOnlyItsOwnCard() {
    let core = Core()
    core.refuse = "registry.npmjs.org didn't answer"
    let (model, _, _) = waiting(core)
    model.check(in: 12)
    #expect(
        model.approvals[12]?.auditLines == [
            Approval.Line(text: "Check failed: registry.npmjs.org didn't answer", warn: true)
        ])
    #expect(model.approvals[12]?.runLabel == "Run without checking")

    core.refuse = nil
    core.hold = true
    model.check(in: 12)
    model.check(in: 12)
    #expect(core.asked.count == 2, "a second press while checking sends nothing")
    model.apply(.ended(EndedEvent(chat: 12, approval: "m4N2", why: "changed")))
    model.apply(.ask(card(approval: "n5P3")))
    core.facts = [clean()]
    core.held?(.success(.checked(core.facts)))
    #expect(model.approvals[12]?.audit == .notChecked, "the old card's answer doesn't land on the new one")
}

@Test func agesReadPlainly() {
    #expect(Approval.age(1) == "1 day old")
    #expect(Approval.age(13) == "13 days old")
    #expect(Approval.age(35) == "5 weeks old")
    #expect(Approval.age(400) == "13 months old")
    #expect(Approval.age(800) == "2 years old")
}

@MainActor @Test func toolFoldersSendTheWholeListAndShowTheCoresRefusal() {
    let core = Core()
    let m = AppModel(link: core)
    m.addToolFolder("/Users/me/.nvm/versions/node/v22.0.0")
    m.addToolFolder("/Users/me/.bun")
    #expect(m.toolFolders == ["/Users/me/.nvm/versions/node/v22.0.0", "/Users/me/.bun"])
    m.addToolFolder("/Users/me/.bun")
    #expect(m.toolsProblem == "/Users/me/.bun is already a tool folder.")
    m.addToolFolder("/Users/me/Documents")
    #expect(m.toolsProblem == "it holds your own files or keys", "the core's own words")
    #expect(m.toolFolders.count == 2, "the screen shows what the core kept")
    m.removeToolFolder("/Users/me/.bun")
    #expect(core.folders == "/Users/me/.nvm/versions/node/v22.0.0" && m.toolsProblem == nil)
}

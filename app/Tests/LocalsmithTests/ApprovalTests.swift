import AppKit
import Foundation
import SwiftUI
import Testing

@testable import Localsmith

/// A core that answers every ask with `done`, and keeps what it was asked.
private final class Core: Asking {
    var asked: [Ask] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        done(.success(.done))
    }
}

private let start = Date(timeIntervalSince1970: 1_796_342_400)

private func event(_ what: String, detail: String? = nil, risk: String? = nil, always: Bool = true) -> AskEvent {
    AskEvent(
        chat: 12, message: 322, approval: "k7Q2", kind: always ? "command" : "edit", fingerprint: "b41c",
        shows: Shows(what: what, detail: detail, risk: risk, always: always))
}

/// A model with one approval waiting in chat 12, shown at `start`, and a clock you move.
@MainActor private func waiting(_ e: AskEvent) -> (AppModel, Core, (TimeInterval) -> Void) {
    let core = Core()
    let model = AppModel(link: core)
    var at = start
    model.now = { at }
    model.apply(.ask(e))
    return (model, core, { at = start.addingTimeInterval($0) })
}

private func answers(_ core: Core) -> [Choice] {
    core.asked.compactMap { if case .answer(_, _, let say) = $0 { say } else { nil } }
}

@MainActor @Test func attackEFastClicksAndReturnNeverAllow() {
    let (model, core, wait) = waiting(event("Run make test"))
    wait(0.5)
    model.answer(.allow, in: 12)
    model.answer(.always, in: 12)
    #expect(answers(core).isEmpty && model.approvals[12] != nil, "Allow sleeps for 0.8 s")
    wait(1)
    model.press(.returnKey, in: 12)
    #expect(answers(core) == [.deny], "Return is Deny, the default button")
    #expect(model.approvals[12] == nil)

    let (risky, riskyCore, later) = waiting(event("Run rm -rf build", risk: "deletes files"))
    later(5)
    risky.press(.commandReturn, in: 12)
    #expect(answers(riskyCore).isEmpty, "no key allows a risky action")
    risky.answer(.allow, in: 12)
    #expect(answers(riskyCore) == [.allow], "a click on Allow still works")
}

@MainActor @Test func theAnswerNamesTheApprovalAndWhatWasShown() {
    let (model, core, wait) = waiting(event("Run make test"))
    wait(1)
    model.answer(.always, in: 12)
    #expect(core.asked == [.answer(approval: "k7Q2", fingerprint: "b41c", say: .always)])
    model.answer(.allow, in: 12)
    #expect(core.asked.count == 1, "one answer per approval")
}

@MainActor @Test func alwaysAllowOnlyWhereTheCoreOffersIt() {
    let (model, core, wait) = waiting(event("Edit src/cart.py", detail: "+ x", always: false))
    wait(1)
    model.answer(.always, in: 12)
    #expect(answers(core).isEmpty)
    #expect(model.approvals[12]?.offersAlways == false)
}

@MainActor @Test func longTextMustBeReadToTheEndBeforeAllow() {
    let diff = (1...40).map { "+ line \($0)" }.joined(separator: "\n")
    let (model, core, wait) = waiting(event("Edit src/cart.py", detail: diff, always: false))
    wait(5)
    model.answer(.allow, in: 12)
    #expect(answers(core).isEmpty)
    model.readToEnd(in: 12)
    model.answer(.allow, in: 12)
    #expect(answers(core) == [.allow])
    #expect(Approval(event("x", detail: "a\nb"), shown: start).readToEnd, "short text needs no scrolling")
}

@Test func hiddenReversedAndLookAlikeLettersShowAsCodes() {
    let card = Approval(
        event("m\u{430}ke test\u{202E}", detail: "+ caf\u{E9}\u{200B}\n+ \u{2066}x", risk: "red\u{7}"), shown: start)
    #expect(card.what == "m<U+0430>ke test<U+202E>")
    #expect(card.detail == "+ caf\u{E9}<U+200B>\n+ <U+2066>x", "a diff keeps é and its line breaks")
    #expect(card.risk == "red<U+0007>")
    #expect(Approval.codes("make test", strict: true) == "make test")
}

@MainActor @Test func typingWhileAnApprovalWaitsSendsTheMessageAndTheCardGoes() {
    let (model, core, _) = waiting(event("Run make test"))
    model.screen = .chat(12)
    model.drafts[.chat(12)] = "allow"
    model.send()
    #expect(model.approvals[12] == nil)
    #expect(core.asked.contains(.chatSend(chat: 12, text: "allow")), "sent as a message; the core denies")
    #expect(answers(core).isEmpty, "never as an answer")
}

@MainActor @Test func anEndedApprovalLeavesOnlyItsOwnCard() {
    let (model, _, _) = waiting(event("Run make test"))
    model.apply(.ended(EndedEvent(chat: 12, approval: "older", why: "Stopped")))
    #expect(model.approvals[12] != nil)
    model.apply(.ended(EndedEvent(chat: 12, approval: "k7Q2", why: "Stopped")))
    #expect(model.approvals[12] == nil)
}

private func planCard(_ plan: String = "1. Fix the rounding\n2. Run the tests") -> AskEvent {
    AskEvent(
        chat: 12, message: 322, approval: "p3R8", kind: "plan", fingerprint: "e07a",
        shows: Shows(what: "Approve this plan?", detail: plan, risk: nil, always: false))
}

@MainActor @Test func attackFAPlanLeavesPlanModeOnlyByItsOwnApproveButtonsOnceReady() {
    let (model, core, wait) = waiting(planCard())
    wait(0.5)
    model.answer(.manual, in: 12)
    model.press(.commandReturn, in: 12)
    #expect(answers(core).isEmpty, "not before 0.8 s")
    wait(1)
    model.answer(.allow, in: 12)
    model.answer(.always, in: 12)
    #expect(answers(core).isEmpty, "Allow is no way out of Plan mode")
    model.answer(.acceptEdits, in: 12)
    #expect(answers(core) == [.acceptEdits])
    #expect(model.approvals[12] == nil)
}

@MainActor @Test func keepPlanningIsTheDefaultAndCommandReturnApprovesInManual() {
    let (model, core, wait) = waiting(planCard())
    model.press(.returnKey, in: 12)
    #expect(answers(core) == [.deny], "Return keeps planning, even at once")
    model.apply(.ask(planCard()))
    wait(1)
    model.press(.commandReturn, in: 12)
    #expect(answers(core) == [.deny, .manual])
}

@MainActor @Test func aLongPlanMustBeReadToTheEndAndModesAreOnlyForPlans() {
    let long = (1...30).map { "\($0). step" }.joined(separator: "\n")
    let (model, core, wait) = waiting(planCard(long))
    wait(1)
    model.answer(.manual, in: 12)
    #expect(answers(core).isEmpty)
    model.readToEnd(in: 12)
    model.answer(.manual, in: 12)
    #expect(answers(core) == [.manual])
    model.apply(.ask(event("Run make test")))
    wait(3)
    model.answer(.manual, in: 12)
    model.answer(.acceptEdits, in: 12)
    #expect(answers(core) == [.manual], "a command card has no mode answers")
}

@MainActor @Test func attackHAllowingASiteIsOnlyForTheClicksTheCoreOffersItOn() {
    func web(_ site: String?, kind: String = "web") -> AskEvent {
        AskEvent(
            chat: 12, message: 322, approval: "w2B7", kind: kind, fingerprint: "a83d",
            shows: Shows(
                what: "Click the button \"More\" on example.com", detail: nil, risk: nil, always: false, site: site))
    }
    let (model, core, wait) = waiting(web("example.com"))
    model.answer(.site, in: 12)
    #expect(answers(core).isEmpty, "it sleeps for 0.8 s like Allow")
    wait(1)
    model.answer(.always, in: 12)
    #expect(answers(core).isEmpty, "never always")
    model.answer(.site, in: 12)
    #expect(answers(core) == [.site])
    for e in [web(nil), web("example.com", kind: "command")] {
        let (model, core, wait) = waiting(e)
        wait(1)
        model.answer(.site, in: 12)
        #expect(answers(core).isEmpty)
    }
}

@Test func attackHALongAddressCountsAsTheLinesItTakes() {
    #expect(Approval.lines("a\n\nb") == 3)
    #expect(Approval.lines(String(repeating: "x", count: 90)) == 1)
    #expect(Approval.lines(String(repeating: "x", count: 2000)) > Approval.longLines, "so it must be read to its end")
}

/// 23 Dec: the card showed 4 lines of a script of about 90, with Allow already working.
@MainActor @Test func attackEALongCommandIsShownWholeAndReadToItsEndBeforeAllow() {
    let script =
        "Run python3 - <<'EOF'\n" + (1...40).map { "x = \($0)" }.joined(separator: "\n") + "\nrm\u{200B}()\nEOF"
    let (model, core, wait) = waiting(event(script, risk: "too complex to read"))
    wait(5)
    let card = model.approvals[12]
    #expect(card?.what == "Run what's below · 43 lines")
    #expect(card?.detail == script.replacingOccurrences(of: "\u{200B}", with: "<U+200B>"), "every line, codes too")
    model.answer(.allow, in: 12)
    #expect(answers(core).isEmpty)
    model.readToEnd(in: 12)
    model.answer(.allow, in: 12)
    #expect(answers(core) == [.allow])
    let one = Approval(event("Run " + String(repeating: "x", count: 2000)), shown: start)
    #expect(!one.readToEnd && one.detail?.count == 2004, "one very long line too")
    let short = Approval(event("Run a\nb\nc\nd"), shown: start)
    #expect(short.what == "Run a\nb\nc\nd" && short.detail == nil && short.readToEnd, "four lines fit at the top")
    let both = Approval(event("Edit " + String(repeating: "a/", count: 300), detail: "+ x"), shown: start)
    #expect(both.detail?.hasSuffix("a/\n\n+ x") == true, "its diff follows")
}

/// 31 Dec: an edit's lines were all grey.
@MainActor @Test func anEditsLinesAreRedAndGreenAndNothingElsesAre() {
    #expect(Detail.colour("- old", diff: true) == Look.red && Detail.colour("+ new", diff: true) == Look.green)
    #expect(Detail.colour("- old", diff: false) == nil)
    func card(_ kind: String) -> Approval {
        let shows = Shows(what: "Edit a.py", detail: "- a\n+ b\n", risk: nil, always: false)
        return Approval(
            AskEvent(chat: 1, message: 1, approval: "a", kind: kind, fingerprint: "f", shows: shows), shown: start)
    }
    #expect(card("edit").isDiff)
    for other in ["plan", "create", "command", "delete"] { #expect(!card(other).isDiff, "\(other) isn't a diff") }
}

/// 31 Dec: an edit of two lines left most of the card empty.
@MainActor @Test func aShortDetailIsAsTallAsItsLinesAndALongOneScrolls() {
    var ended = 0
    func height(_ lines: Int, zoom: Double = 1) -> CGFloat {
        let text = Array(repeating: "+ x = 1", count: lines).joined(separator: "\n")
        let view = Detail(text: text, diff: true) { ended += 1 }.environment(\.zoom, zoom)
        let host = NSHostingView(rootView: view.frame(width: 600))
        host.layoutSubtreeIfNeeded()
        return NSHostingController(rootView: view).sizeThatFits(in: CGSize(width: 600, height: 1000)).height
    }
    let two = height(2)
    #expect(two > 20 && two < 40, "\(two)")
    #expect(abs(height(4) - 2 * two) < 2)
    #expect(height(12, zoom: 2) == Detail.tallest, "too tall for the card, so it scrolls")
    #expect(ended == 0, "a short one has nothing to read to the end")
    #expect(height(200) <= Detail.tallest)
    #expect(Detail.lines("- a\n+ b\n").map(\.1) == ["- a", "+ b"], "no empty line at the end")
    #expect(Detail.lines("a\n\nb").count == 3 && Detail.lines("").count == 1)
}

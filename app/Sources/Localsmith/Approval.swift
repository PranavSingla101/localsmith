import Foundation

/// The approval panel's rules (GUARDRAILS section 11), apart from drawing, so each is tested.
/// The core writes the card from the action; the app only shows it and sends one answer.
struct Approval: Equatable {
    /// Allow does nothing this long after the card appears, so a click meant for something
    /// else can't land on it.
    static let delay: TimeInterval = 0.8
    /// Text longer than this many lines must be scrolled to its end before Allow works.
    static let longLines = 12
    /// What it does may take this many lines at the top of the card, all of them shown.
    static let topLines = 4

    let ask: AskEvent
    let shown: Date
    var readToEnd: Bool
    /// An install card's audit: Check's four facts for each package (Install.swift).
    var audit: Audit = .notChecked

    init(_ ask: AskEvent, shown: Date) {
        self.ask = ask
        self.shown = shown
        readToEnd = true
        readToEnd = (detail.map(Approval.lines) ?? 0) <= Approval.longLines
    }

    /// One line, such as "Run make test". Every letter beyond plain ASCII shows as a code, so a
    /// look-alike can't pass for the real one, even if the core missed it. One too long for the
    /// top of the card shows whole under it instead, and its size here.
    var what: String {
        let whole = Approval.codes(ask.shows.what, strict: true)
        guard isLong else { return whole }
        return "\(whole.prefix { !$0.isWhitespace }) what's below · \(Approval.lines(whole)) lines"
    }
    /// The long part, such as a diff: hidden and reversing letters show as codes. A command too
    /// long for the top is here whole, so it must be read to its end like a diff. The card cut it
    /// to 4 lines without saying so (23 Dec).
    var detail: String? {
        let whole = isLong ? Approval.codes(ask.shows.what, strict: true) : nil
        let parts = [whole, ask.shows.detail.map { Approval.codes($0, strict: false) }].compactMap { $0 }
        return parts.isEmpty ? nil : parts.joined(separator: "\n\n")
    }
    /// An edit's long part is what it takes out and puts in, each line marked `-` or `+` by the core.
    /// Nothing else is coloured: a plan's list or a new file can start its lines with `-` too.
    var isDiff: Bool { ask.kind == "edit" }
    /// More lines than the top of the card has room for. An install's card shows its command whole.
    private var isLong: Bool {
        install == nil && Approval.lines(Approval.codes(ask.shows.what, strict: true)) > Approval.topLines
    }
    var risk: String? { ask.shows.risk.map { Approval.codes($0, strict: false) } }
    var offersAlways: Bool { ask.shows.always && ask.kind == "command" }
    /// The site whose ordinary clicks you may allow for this chat, where the core offers it.
    var site: String? { ask.kind == "web" ? ask.shows.site.map { Approval.codes($0, strict: true) } : nil }
    /// A plan (F11): Keep planning, Approve in Manual, or Approve in Accept edits.
    var isPlan: Bool { ask.kind == "plan" }

    func ready(at now: Date) -> Bool {
        now.timeIntervalSince(shown) >= Approval.delay && readToEnd
    }

    /// A click on one of the buttons. Deny (Keep planning, on a plan) always works; the rest only
    /// once ready. Always allow only where the core offered it; a plan's two approvals only on a
    /// plan, and Allow never on one.
    func click(_ choice: Choice, at now: Date) -> Choice? {
        switch choice {
        case .deny: return .deny
        case .allow: return ready(at: now) && !isPlan ? .allow : nil
        case .always: return ready(at: now) && offersAlways ? .always : nil
        case .site: return ready(at: now) && site != nil ? .site : nil
        case .manual, .acceptEdits: return ready(at: now) && isPlan ? choice : nil
        }
    }

    enum Key { case returnKey, escape, commandReturn }

    /// A key. Deny is the default button, so Return and Escape deny. Command-Return allows, but
    /// never a risky action and never before it's ready; on a plan it approves in Manual.
    func key(_ key: Key, at now: Date) -> Choice? {
        switch key {
        case .returnKey, .escape: return .deny
        case .commandReturn: return risk == nil && ready(at: now) ? (isPlan ? .manual : .allow) : nil
        }
    }

    /// Lines as drawn: a long one wraps, about every 90 letters.
    static func lines(_ text: String) -> Int {
        text.split(separator: "\n", omittingEmptySubsequences: false).reduce(0) { $0 + 1 + max(0, $1.count - 1) / 90 }
    }

    /// `<U+200B>` for each hidden, reversing or formatting letter; with `strict`, for every
    /// letter beyond plain ASCII too.
    static func codes(_ text: String, strict: Bool) -> String {
        var out = ""
        for u in text.unicodeScalars {
            let category = u.properties.generalCategory
            let hidden = (category == .control && u != "\n" && u != "\t") || category == .format
            if hidden || (strict && !u.isASCII) {
                out += String(format: "<U+%04X>", u.value)
            } else {
                out.unicodeScalars.append(u)
            }
        }
        return out
    }
}

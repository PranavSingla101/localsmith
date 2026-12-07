import Foundation

/// The approval panel's rules (GUARDRAILS section 11), apart from drawing, so each is tested.
/// The core writes the card from the action; the app only shows it and sends one answer.
struct Approval: Equatable {
    /// Allow does nothing this long after the card appears, so a click meant for something
    /// else can't land on it.
    static let delay: TimeInterval = 0.8
    /// Text longer than this many lines must be scrolled to its end before Allow works.
    static let longLines = 12

    let ask: AskEvent
    let shown: Date
    var readToEnd: Bool

    init(_ ask: AskEvent, shown: Date) {
        self.ask = ask
        self.shown = shown
        readToEnd = (ask.shows.detail.map(Approval.lines) ?? 0) <= Approval.longLines
    }

    /// One line, such as "Run make test". Every letter beyond plain ASCII shows as a code, so a
    /// look-alike can't pass for the real one, even if the core missed it.
    var what: String { Approval.codes(ask.shows.what, strict: true) }
    /// The long part, such as a diff: hidden and reversing letters show as codes.
    var detail: String? { ask.shows.detail.map { Approval.codes($0, strict: false) } }
    var risk: String? { ask.shows.risk.map { Approval.codes($0, strict: false) } }
    var offersAlways: Bool { ask.shows.always && ask.kind == "command" }

    func ready(at now: Date) -> Bool {
        now.timeIntervalSince(shown) >= Approval.delay && readToEnd
    }

    /// A click on one of the buttons. Deny always works; Allow and Always allow only once ready,
    /// and Always allow only where the core offered it.
    func click(_ choice: Choice, at now: Date) -> Choice? {
        switch choice {
        case .deny: return .deny
        case .allow: return ready(at: now) ? .allow : nil
        case .always: return ready(at: now) && offersAlways ? .always : nil
        }
    }

    enum Key { case returnKey, escape, commandReturn }

    /// A key. Deny is the default button, so Return and Escape deny. Command-Return allows, but
    /// never a risky action and never before it's ready.
    func key(_ key: Key, at now: Date) -> Choice? {
        switch key {
        case .returnKey, .escape: return .deny
        case .commandReturn: return risk == nil && ready(at: now) ? .allow : nil
        }
    }

    static func lines(_ text: String) -> Int {
        text.split(separator: "\n", omittingEmptySubsequences: false).count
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

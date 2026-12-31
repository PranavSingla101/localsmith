import Foundation

/// One line of the chat list (UI.md section 6), worked out from the saved messages and the reply
/// streaming in. Kept apart from the views so it can be tested.
enum ChatRow: Hashable, Identifiable {
    case you(id: UInt64, text: String)
    /// A steering message (F12): waiting to be read, with edit and delete, or read.
    case steer(id: UInt64, text: String, waiting: Bool)
    /// The model's thinking, folded, above what it says. Its own row, so opening it slides the reply
    /// down whole.
    case thinking(id: UInt64, text: String)
    case agent(id: UInt64, text: String)
    /// Switching models and undoing leave a divider. An undo's can be undone (`undo`).
    case divider(id: UInt64, text: String, undo: Bool = false)
    /// A tool call: "Read src/a.rs · 48 lines", with its tool (for the icon) and how it ended.
    /// `page`: a web page it made or edited, to open in your browser.
    case step(
        id: UInt64, text: String, problem: Bool, tool: String = "", state: StepState = .done, page: String? = nil)
    /// What a task is doing now: "Waiting for the model", "Loading", "Writing", or why it ended,
    /// with a button for what you can do about it, on the chat's last task.
    case state(id: UInt64, text: String, problem: Bool, fix: String? = nil)
    /// "Continue" under the chat's last task when it stopped or was interrupted (UI.md section 6).
    case resume(id: UInt64)
    /// The evidence line at the end of a task, from the app (GUARDRAILS section 16), with each
    /// file and command it counted. A failed command marks it as a problem.
    case evidence(id: UInt64, line: String, details: [String], red: [String])

    var id: String {
        switch self {
        case .you(let id, _): "y\(id)"
        case .steer(let id, _, let waiting): waiting ? "w\(id)" : "y\(id)"
        case .thinking(let id, _): "h\(id)"
        case .agent(let id, _): "a\(id)"
        case .divider(let id, _, _): "d\(id)"
        case .state(let id, _, _, _): "s\(id)"
        case .step(let id, _, _, _, _, _): "t\(id)"
        case .resume(let id): "r\(id)"
        case .evidence(let id, _, _, _): "e\(id)"
        }
    }

    static func build(
        _ messages: [Message], live: [UInt64: AppModel.Live], names: [String: String], steers: [AppModel.Steer] = [],
        fitsNow: Bool = false
    ) -> [ChatRow] {
        var rows: [ChatRow] = []
        var lastModel: String?
        let lastTask = messages.lastIndex { $0.role == .user }
        var ending: ChatRow?  // the evidence line goes after everything the task did
        for (i, m) in messages.enumerated() {
            switch m.role {
            case .user:
                if let e = ending { rows.append(e) }
                ending = m.evidence.map { evidence(m.message, $0) }
                rows.append(.you(id: m.message, text: m.text))
                let answered = messages.indices.contains(i + 1) && messages[i + 1].role != .user
                if let l = live[m.message], !answered {
                    rows += reply(m.message, text: l.text, thinking: l.thinking)
                    for (n, s) in l.steps.enumerated() {
                        rows += l.read.filter { $0.after == n }.map { .steer(id: $0.id, text: $0.text, waiting: false) }
                        rows.append(step(s))
                    }
                    rows += l.read.filter { $0.after >= l.steps.count }.map {
                        .steer(id: $0.id, text: $0.text, waiting: false)
                    }
                }
                if let s = state(m.state, why: m.why, live: live[m.message]) {
                    let fix = i == lastTask && m.state == .failed ? fix(m.why, fitsNow: fitsNow) : nil
                    rows.append(.state(id: m.message, text: s.0, problem: s.1, fix: fix))
                }
                if i == lastTask, [.stopped, .interrupted].contains(m.state) {
                    rows.append(.resume(id: m.message))
                }
            case .assistant:
                if let model = m.model {
                    if let last = lastModel, last != model {
                        rows.append(.divider(id: m.message, text: "Switched to \(names[model] ?? model)"))
                    }
                    lastModel = model
                }
                rows += reply(m.message, text: m.text, thinking: m.thinking ?? "")
            case .steer:
                rows.append(.steer(id: m.message, text: m.text, waiting: false))
            case .tool:
                let state = m.step?.state ?? .done
                let why = m.why.map { " · \(state.rawValue): \($0)" } ?? ""
                rows.append(
                    .step(
                        id: m.message, text: m.text + why, problem: [.failed, .blocked, .denied].contains(state),
                        tool: m.step?.tool ?? "", state: state))
            case .check:  // the app's own run of your check command; its text says so
                rows.append(
                    .step(
                        id: m.message, text: m.state == .failed ? m.text : passed(m.text), problem: m.state == .failed,
                        tool: "check",
                        state: m.state == .failed ? .failed : .done))
            case .summary:  // the model's summary; you still see every message (F18)
                rows.append(.divider(id: m.message, text: "Older messages summarised for the model"))
            case .divider:
                if let e = ending { rows.append(e) }
                ending = nil
                rows.append(.divider(id: m.message, text: m.text, undo: true))
            }
        }
        if let e = ending { rows.append(e) }
        return PageOpener.mark(rows) + steers.map { .steer(id: $0.id, text: $0.text, waiting: true) }
    }

    static let loadAnyway = "Load Anyway", tryAgain = "Try Again"

    /// The button for a failure you can do something about. `fitsNow`: the model has room by now.
    static func fix(_ why: String?, fitsNow: Bool) -> String? {
        guard let why else { return nil }
        if why.contains("llama-server") { return "Choose llama-server…" }
        let tooBig = why.hasPrefix("it doesn't fit")
        if fitsNow, tooBig || why.hasPrefix("memory pressure is red") { return tryAgain }
        return tooBig ? loadAnyway : nil
    }

    /// What the model said, under its thinking if it did any. Thinking with no words yet is one row.
    private static func reply(_ id: UInt64, text: String, thinking: String) -> [ChatRow] {
        guard !thinking.isEmpty else { return [.agent(id: id, text: text)] }
        return [.thinking(id: id, text: thinking)] + (text.isEmpty ? [] : [.agent(id: id, text: text)])
    }

    static func evidence(_ id: UInt64, _ e: Evidence) -> ChatRow {
        let files = e.files.map { "\($0.how.prefix(1).uppercased())\($0.how.dropFirst()): \($0.path)" }
        let commands = e.commands.map {
            "Ran \(StepLine.folded($0.command).map { "\($0)…" } ?? $0.command) · \($0.ok ? "" : "failed, ")\($0.end)"
        }
        var check: [String] = []
        if let c = e.check {
            let tries = c.tries == 1 ? "1 try" : "\(c.tries) tries"
            check.append(
                "Check \(c.command) · \(c.end.rawValue.replacingOccurrences(of: "_", with: " ")), \(c.why) · \(tries)")
            check += c.tests.map { "Test or control file changed: \($0)" }
        }
        let checkProblem = e.check.map { $0.end != .passed || !$0.tests.isEmpty && $0.kept != true } ?? false
        // The ones not found first; a page can write anything, so odd letters show as codes.
        let quotes = (e.quotes ?? []).sorted { $0.page == nil && $1.page != nil }.map { q in
            let text = "“\(Approval.codes(q.text, strict: false))”"
            guard let page = q.page else { return "✕ Not on any page it read: \(text)" }
            return "\(text) · \(page)\(q.given ? "" : ", an address the answer doesn't give")"
        }
        let unfound = e.quotes?.contains { $0.page == nil } ?? false
        let parts = e.line.components(separatedBy: " · ")
        let ran = parts.first { $0.contains("command") && $0.hasSuffix(" failed") }
        let red = [
            ran.flatMap { $0.components(separatedBy: ", ").last },
            checkProblem || [.partly, .failed].contains(e.tests?.end) ? (parts.count > 2 ? parts[2] : e.line) : nil,
            unfound ? parts.last : nil,
        ].compactMap { $0 }
        return .evidence(id: id, line: e.line, details: files + commands + check + tests(e.tests) + quotes, red: red)
    }

    /// The tests the model ran, said to be its own choice: only your check command makes a "Check".
    private static func tests(_ t: Evidence.Tests?) -> [String] {
        guard let t else { return [] }
        let command = StepLine.folded(t.command).map { "\($0)…" } ?? t.command
        let end =
            switch t.end {
            case .passed: "passed"
            case .partly: "passed, but earlier tests never did"
            case .failed: "didn't pass"
            case .unknown: "result not known, as the command hides it"
            }
        return ["Tests the model chose to run: \(command) · \(end)"]
            + t.tests.map { "Test or control file \($0.how): \($0.path)" }
            + t.after.map { "Changed after the tests: \($0)" }
    }

    /// A passed check's row without the words: its tick says it, and the evidence line just under
    /// it has them. They showed twice, with two ticks here (31 Dec). Any other result keeps its words.
    private static func passed(_ text: String) -> String {
        let words = " · ✓ Check passed"
        return text.hasSuffix(words) ? String(text.dropLast(words.count)) : text
    }

    /// A step as it streams: what, then its state or result.
    static func step(_ s: StepEvent) -> ChatRow {
        let after: String? =
            switch s.state {
            case .done: s.result
            case .waiting: "needs you"
            case .running: nil  // a spinner shows it
            default: s.result.map { "\(s.state.rawValue): \($0)" } ?? s.state.rawValue
            }
        let problem = [.failed, .blocked, .denied].contains(s.state)
        let text = [s.what, after].compactMap { $0 }.joined(separator: " · ")
        return .step(
            id: s.step, text: s.tool == "check" ? passed(text) : text, problem: problem, tool: s.tool, state: s.state)
    }

    /// The state line under your message, or nil once it's done.
    private static func state(_ s: TaskState, why: String?, live: AppModel.Live?) -> (String, Bool)? {
        let because = why.map { ": \($0)" } ?? ""
        return switch s {
        case .queued: ("Waiting for the model", false)
        case .loading: ("Loading the model…", false)
        case .working:
            live?.text.isEmpty == false ? nil : (live?.thinking.isEmpty == false ? "Thinking…" : "Reading…", false)
        case .waiting: ("Needs you", false)
        case .done: nil
        case .stopped: ("Stopped" + because, false)
        case .failed: ("Failed" + because, true)
        case .interrupted: ("Interrupted" + because, true)
        }
    }
}

import Foundation

/// One line of the chat list (UI.md section 6), worked out from the saved messages and the reply
/// streaming in. Kept apart from the views so it can be tested.
enum ChatRow: Hashable, Identifiable {
    case you(id: UInt64, text: String)
    case agent(id: UInt64, text: String, thinking: String?)
    /// Switching models leaves a divider.
    case divider(id: UInt64, text: String)
    /// A tool call: "Read src/a.rs · 48 lines".
    case step(id: UInt64, text: String, problem: Bool)
    /// What a task is doing now: "Waiting for the model", "Loading", "Writing", or why it ended.
    case state(id: UInt64, text: String, problem: Bool)
    /// "Continue" under the chat's last task when it stopped or was interrupted (UI.md section 6).
    case resume(id: UInt64)

    var id: String {
        switch self {
        case .you(let id, _): "y\(id)"
        case .agent(let id, _, _): "a\(id)"
        case .divider(let id, _): "d\(id)"
        case .state(let id, _, _): "s\(id)"
        case .step(let id, _, _): "t\(id)"
        case .resume(let id): "r\(id)"
        }
    }

    static func build(_ messages: [Message], live: [UInt64: AppModel.Live], names: [String: String]) -> [ChatRow] {
        var rows: [ChatRow] = []
        var lastModel: String?
        let lastTask = messages.lastIndex { $0.role == .user }
        for (i, m) in messages.enumerated() {
            switch m.role {
            case .user:
                rows.append(.you(id: m.message, text: m.text))
                let answered = messages.indices.contains(i + 1) && messages[i + 1].role != .user
                if let l = live[m.message], !answered {
                    rows.append(.agent(id: m.message, text: l.text, thinking: l.thinking.isEmpty ? nil : l.thinking))
                    rows += l.steps.map(step)
                }
                if let s = state(m.state, live: live[m.message]) {
                    rows.append(.state(id: m.message, text: s.0, problem: s.1))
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
                rows.append(.agent(id: m.message, text: m.text, thinking: m.thinking))
            case .tool:
                rows.append(.step(id: m.message, text: m.text, problem: false))
            }
        }
        return rows
    }

    /// A step as it streams: what, then its state or result.
    static func step(_ s: StepEvent) -> ChatRow {
        let after: String? =
            switch s.state {
            case .done: s.result
            case .waiting: "needs you"
            case .running: "…"
            default: s.result.map { "\(s.state.rawValue): \($0)" } ?? s.state.rawValue
            }
        let problem = [.failed, .blocked, .denied].contains(s.state)
        return .step(id: s.step, text: [s.what, after].compactMap { $0 }.joined(separator: " · "), problem: problem)
    }

    /// The state line under your message, or nil once it's done.
    private static func state(_ s: TaskState, live: AppModel.Live?) -> (String, Bool)? {
        switch s {
        case .queued: ("Waiting for the model", false)
        case .loading: ("Loading the model…", false)
        case .working:
            live?.text.isEmpty == false ? nil : (live?.thinking.isEmpty == false ? "Thinking…" : "Reading…", false)
        case .waiting: ("Needs you", false)
        case .done: nil
        case .stopped: ("Stopped", false)
        case .failed: ("Failed", true)
        case .interrupted: ("Interrupted", true)
        }
    }
}

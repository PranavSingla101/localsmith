import SwiftUI

/// One of the agent's steps: an icon for its tool, a command in code type, and a mark for how it
/// ended. They looked like the reply's own text, and a failed one like one that worked (19 Dec).
/// A long command is one line until you click it: a script filled the whole chat (23 Dec).
struct StepLine: View {
    let text: String
    let problem: Bool
    let tool: String
    let state: StepState
    /// Held by the list, so the row grows to fit.
    var open = false
    var toggle: () -> Void = {}
    @State private var hovering = false

    var body: some View {
        let parts = StepLine.command(text, tool: tool)
        HStack(alignment: .firstTextBaseline, spacing: 7) {
            Image(systemName: StepLine.icon(tool)).frame(width: 16)
            if let parts, let first = StepLine.folded(parts.command) {
                VStack(alignment: .leading, spacing: 6) {
                    fold(first)
                    if open { words(Text(parts.command).monospaced()).zfont(.callout) }
                    if !parts.after.isEmpty, problem || open || state == .waiting { words(Text(parts.after)) }
                }
            } else {
                words(parts.map { Text("Run ") + Text($0.command).monospaced() + Text($0.end) } ?? Text(text))
                mark
            }
        }
        .zfont(.body)
        .foregroundStyle(Color(problem ? Look.red : Look.quiet))
    }

    private func words(_ text: Text) -> some View {
        text.textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
    }

    /// The one line: its start, how it ended, and the same arrow as Thinking.
    private func fold(_ first: String) -> some View {
        HStack(spacing: 7) {
            Button(action: toggle) {
                HStack(spacing: 5) {
                    (Text("Run ") + Text(first).monospaced()).lineLimit(1).truncationMode(.tail)
                    Image(systemName: open ? "chevron.down" : "chevron.right")
                        .zfont(.caption2, weight: .semibold).frame(width: 12, height: 12)
                }
                .foregroundStyle(Color(hovering ? Look.text : problem ? Look.red : Look.quiet))
                .contentShape(.rect)
            }
            .buttonStyle(.plain).onHover { hovering = $0 }
            .help(open ? "Hide the command" : "Show the whole command")
            .accessibilityLabel("Run \(first)").accessibilityValue(open ? "open" : "closed")
            mark
        }
    }

    @ViewBuilder private var mark: some View {
        switch state {
        case .running: ProgressView().controlSize(.mini)
        case .done: Image(systemName: "checkmark").foregroundStyle(Color(Look.green)).accessibilityLabel("done")
        case .waiting: EmptyView()  // its text says "needs you"
        case .cancelled: Image(systemName: "minus").accessibilityLabel("cancelled")
        case .failed, .blocked, .denied: Image(systemName: "xmark").accessibilityLabel(state.rawValue)
        }
    }

    /// A command step's command, and how it ended (`end` with its " · "). Nil for other steps.
    nonisolated static func command(_ text: String, tool: String) -> (command: String, end: String, after: String)? {
        guard tool == "run_command", text.hasPrefix("Run ") else { return nil }
        let rest = String(text.dropFirst(4))
        guard let dot = rest.range(of: " · ", options: .backwards), !rest[dot.upperBound...].contains("\n")
        else { return (rest, "", "") }
        return (String(rest[..<dot.lowerBound]), String(rest[dot.lowerBound...]), String(rest[dot.upperBound...]))
    }

    /// The one line shown for a command of several lines or too long for one; nil when it's short.
    nonisolated static func folded(_ command: String) -> String? {
        let first = command.prefix { $0 != "\n" }
        return first.count < command.count || command.count > 110 ? String(first) : nil
    }

    static func icon(_ tool: String) -> String {
        switch tool {
        case "read_file": "doc.text"
        case "list_files": "folder"
        case "search_files": "magnifyingglass"
        case "create_file": "doc.badge.plus"
        case "edit_file": "pencil"
        case "delete_file": "trash"
        case "run_command": "terminal"
        case "update_tasks": "checklist"
        case "submit_plan": "list.bullet.clipboard"
        case "check": "checkmark.seal"
        case "propose_install": "shippingbox"
        case let t where t.hasPrefix("web_"): "globe"
        default: "wrench.and.screwdriver"
        }
    }
}

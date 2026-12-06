import AppKit
import SwiftUI

/// The chat's messages as an AppKit list, so long chats and streaming stay smooth (ARCHITECTURE
/// section 14). New text follows the bottom unless you've scrolled up (UI.md section 6).
struct ChatList: NSViewRepresentable {
    let rows: [ChatRow]

    func makeCoordinator() -> Lister { Lister() }

    func makeNSView(context: Context) -> NSScrollView {
        let table = NSTableView()
        table.addTableColumn(NSTableColumn(identifier: .init("row")))
        table.headerView = nil
        table.usesAutomaticRowHeights = true
        table.selectionHighlightStyle = .none
        table.backgroundColor = Look.background
        table.intercellSpacing = NSSize(width: 0, height: 14)
        table.dataSource = context.coordinator
        table.delegate = context.coordinator
        table.setAccessibilityLabel("Messages")
        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = true
        scroll.backgroundColor = Look.background
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let table = scroll.documentView as? NSTableView, context.coordinator.rows != rows else { return }
        let clip = scroll.contentView
        let atBottom = clip.bounds.maxY >= table.frame.height - 40
        context.coordinator.rows = rows
        table.reloadData()
        if atBottom, !rows.isEmpty { table.scrollRowToVisible(rows.count - 1) }
    }
}

final class Lister: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    var rows: [ChatRow] = []

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let cell = NSHostingView(rootView: RowView(row: rows[row]))
        cell.translatesAutoresizingMaskIntoConstraints = false
        return cell
    }
}

/// One row, centred in the 760-point column.
private struct RowView: View {
    let row: ChatRow
    @State private var showThinking = false

    var body: some View {
        content.frame(maxWidth: Look.column, alignment: .leading).padding(.horizontal, 24)
            .frame(maxWidth: .infinity)
    }

    @ViewBuilder private var content: some View {
        switch row {
        case .you(_, let text):
            HStack {
                Spacer(minLength: 80)
                Text(text).textSelection(.enabled).padding(.horizontal, 14).padding(.vertical, 9)
                    .background(Color(Look.card), in: .rect(cornerRadius: 14))
            }.accessibilityElement(children: .combine).accessibilityLabel("You: \(text)")
        case .agent(_, let text, let thinking):
            VStack(alignment: .leading, spacing: 6) {
                if let thinking {
                    Button(showThinking ? "▾ Thinking" : "▸ Thinking") { showThinking.toggle() }
                        .buttonStyle(.plain).foregroundStyle(Color(Look.quiet))
                    if showThinking { Text(thinking).foregroundStyle(Color(Look.quiet)).textSelection(.enabled) }
                }
                Text(text).textSelection(.enabled)
            }
        case .divider(_, let text):
            HStack {
                line
                Text(text).font(.caption).foregroundStyle(Color(Look.quiet))
                line
            }
        case .state(_, let text, let problem):
            Text(text).font(.callout).foregroundStyle(Color(problem ? Look.red : Look.quiet))
        }
    }

    private var line: some View { Rectangle().fill(Color(Look.lines)).frame(height: 1) }
}

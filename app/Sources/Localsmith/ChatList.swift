import AppKit
import SwiftUI

/// The chat's messages as an AppKit list, so long chats and streaming stay smooth (ARCHITECTURE
/// section 14). New text follows the bottom unless you've scrolled up (UI.md section 6).
struct ChatList: NSViewRepresentable {
    let rows: [ChatRow]
    /// Continue was clicked.
    var resume: () -> Void = {}
    /// Edit and delete on a steering message still waiting.
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    /// "Undo to here" on a message or divider; nil outside a project, where there's no undo.
    var undo: ((UInt64) -> Void)?

    func makeCoordinator() -> Lister { Lister() }

    func makeNSView(context: Context) -> NSScrollView {
        let table = ListTable()
        let column = NSTableColumn(identifier: .init("row"))
        column.resizingMask = .autoresizingMask
        table.addTableColumn(column)
        table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        table.headerView = nil
        table.selectionHighlightStyle = .none
        table.backgroundColor = Look.background
        table.intercellSpacing = NSSize(width: 0, height: 14)
        table.dataSource = context.coordinator
        table.delegate = context.coordinator
        table.setAccessibilityLabel("Messages")
        context.coordinator.table = table
        let scroll = NSScrollView()
        scroll.documentView = table
        scroll.hasVerticalScroller = true
        scroll.drawsBackground = true
        scroll.backgroundColor = Look.background
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        context.coordinator.resume = resume
        context.coordinator.undo = undo
        context.coordinator.editSteer = editSteer
        context.coordinator.deleteSteer = deleteSteer
        guard let table = scroll.documentView as? NSTableView else { return }
        // Each row is its own hosting view, which the zoom value doesn't reach, so it's passed on.
        if context.coordinator.zoom != context.environment.zoom {
            context.coordinator.zoom = context.environment.zoom
            table.reloadData()
            table.noteHeightOfRows(withIndexesChanged: IndexSet(integersIn: 0..<table.numberOfRows))
        }
        guard context.coordinator.rows != rows else { return }
        let clip = scroll.contentView
        let atBottom = clip.bounds.maxY >= table.frame.height - 40
        context.coordinator.rows = rows
        table.reloadData()
        if atBottom, !rows.isEmpty { table.scrollRowToVisible(rows.count - 1) }
    }
}

/// Measures its rows again when its width changes, so text wraps to the new width.
final class ListTable: NSTableView {
    override func setFrameSize(_ newSize: NSSize) {
        let widthChanged = newSize.width != frame.width
        super.setFrameSize(newSize)
        if widthChanged, numberOfRows > 0 {
            noteHeightOfRows(withIndexesChanged: IndexSet(integersIn: 0..<numberOfRows))
        }
    }
}

@MainActor final class Lister: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    var rows: [ChatRow] = []
    var resume: () -> Void = {}
    var undo: ((UInt64) -> Void)?
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    var zoom: Double = 1
    weak var table: NSTableView?
    /// Rows whose thinking is open, kept here so a row keeps it while the reply streams.
    private(set) var open: Set<String> = []
    /// Measured heights by row, width and thinking open, so a long chat isn't measured again on
    /// every streamed word; only the rows that changed are.
    private var measured: [Key: CGFloat] = [:]

    private struct Key: Hashable {
        let id: String
        let row: Int
        let width: Int
        let open: Bool
        let zoom: Double
    }

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        NSHostingView(rootView: zoomed(row))
    }

    /// The row's height at the table's width: a reply that wraps gets a row tall enough for all of
    /// its lines (the automatic height measured one line, so long replies were cut off, 7 Dec).
    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat {
        height(of: row, width: tableView.bounds.width)
    }

    func height(of row: Int, width: CGFloat) -> CGFloat {
        let r = rows[row]
        let key = Key(id: r.id, row: r.hashValue, width: Int(width.rounded()), open: open.contains(r.id), zoom: zoom)
        if let h = measured[key] { return h }
        let fits = NSHostingController(rootView: zoomed(row))
            .sizeThatFits(in: CGSize(width: max(width, 1), height: .greatestFiniteMagnitude))
        let h = max(ceil(fits.height), 1)
        if measured.count > 4000 { measured.removeAll() }
        measured[key] = h
        return h
    }

    func toggleThinking(_ id: String) {
        if open.remove(id) == nil { open.insert(id) }
        guard let table, let i = rows.firstIndex(where: { $0.id == id }) else { return }
        table.reloadData(forRowIndexes: [i], columnIndexes: [0])
        table.noteHeightOfRows(withIndexesChanged: [i])
    }

    /// The row with the window's base font and zoom, which a hosting view doesn't inherit.
    private func zoomed(_ row: Int) -> some View {
        view(for: row).zfont(.body).environment(\.zoom, zoom)
    }

    private func view(for row: Int) -> RowView {
        let r = rows[row]
        return RowView(
            row: r, thinkingOpen: open.contains(r.id), resume: { [weak self] in self?.resume() },
            undo: undo, editSteer: { [weak self] in self?.editSteer($0) },
            deleteSteer: { [weak self] in self?.deleteSteer($0) },
            toggleThinking: { [weak self] in self?.toggleThinking(r.id) })
    }
}

/// One row, centred in the 760-point column. Text wraps; nothing in a row is cut short.
struct RowView: View {
    let row: ChatRow
    var thinkingOpen = false
    var resume: () -> Void = {}
    var undo: ((UInt64) -> Void)?
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    var toggleThinking: () -> Void = {}

    var body: some View {
        content.frame(maxWidth: Look.column, alignment: .leading).padding(.horizontal, 24)
            .frame(maxWidth: .infinity)
    }

    @ViewBuilder private var content: some View {
        switch row {
        case .you(let id, let text):
            HStack(alignment: .top) {
                Spacer(minLength: 80)
                VStack(alignment: .trailing, spacing: 4) {
                    wrapping(text).padding(.horizontal, 14).padding(.vertical, 9)
                        .background(Color(Look.card), in: .rect(cornerRadius: 14))
                        .accessibilityLabel("You: \(text)")
                    if let undo {
                        Button("↶ Undo to here") { undo(id) }.buttonStyle(.plain).zfont(.caption)
                            .foregroundStyle(Color(Look.quiet))
                            .help("Shows what would change, then puts files back as they were before this message")
                    }
                }
            }
        case .steer(let id, let text, let waiting):
            HStack(alignment: .top) {
                Spacer(minLength: 80)
                VStack(alignment: .trailing, spacing: 4) {
                    wrapping(text).padding(.horizontal, 14).padding(.vertical, 9)
                        .background(Color(Look.card), in: .rect(cornerRadius: 14))
                        .opacity(waiting ? 0.7 : 1)
                        .accessibilityLabel(waiting ? "Waiting to be read: \(text)" : "You: \(text)")
                    if waiting {
                        HStack(spacing: 10) {
                            Text("Will be read after this step")
                            Button("Edit") { editSteer(id) }.buttonStyle(.plain)
                            Button("Delete") { deleteSteer(id) }.buttonStyle(.plain)
                        }
                        .zfont(.caption).foregroundStyle(Color(Look.quiet))
                    }
                }
            }
        case .agent(_, let text, let thinking):
            VStack(alignment: .leading, spacing: 6) {
                if let thinking {
                    Button(thinkingOpen ? "▾ Thinking" : "▸ Thinking", action: toggleThinking)
                        .buttonStyle(.plain).foregroundStyle(Color(Look.quiet))
                    if thinkingOpen { wrapping(thinking).foregroundStyle(Color(Look.quiet)) }
                }
                wrapping(text)
            }
        case .divider(let id, let text, let canUndo):
            HStack {
                line
                Text(text).zfont(.caption).foregroundStyle(Color(Look.quiet))
                if canUndo, let undo {
                    Button("Undo the undo") { undo(id) }.buttonStyle(.plain).zfont(.caption)
                }
                line
            }
        case .state(_, let text, let problem), .step(_, let text, let problem):
            wrapping(text).zfont(.callout).foregroundStyle(Color(problem ? Look.red : Look.quiet))
        case .resume:
            Button("Continue", action: resume).accessibilityHint("Sends “Continue” as your message")
        case .evidence(_, let line, let details, let problem):
            EvidenceView(line: line, details: details, problem: problem)
        }
    }

    private func wrapping(_ text: String) -> some View {
        Text(text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
    }

    private var line: some View { Rectangle().fill(Color(Look.lines)).frame(height: 1) }
}

/// The app's evidence line: one line, opened to list each file and command. Marked as the
/// app's, so it can't be mistaken for the model's words.
struct EvidenceView: View {
    let line: String
    let details: [String]
    let problem: Bool
    @State private var open = false

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button {
                open.toggle()
            } label: {
                Text("\(details.isEmpty ? "" : open ? "▾ " : "▸ ")\(line)")
                    .foregroundStyle(Color(problem ? Look.red : Look.quiet))
            }
            .buttonStyle(.plain).disabled(details.isEmpty)
            .help("From Localsmith, not the model")
            .accessibilityLabel("Checked by Localsmith: \(line)")
            if open {
                ForEach(details, id: \.self) { Text($0).textSelection(.enabled) }
                    .zfont(.callout).foregroundStyle(Color(Look.quiet)).padding(.leading, 14)
            }
        }
        .zfont(.callout)
        .padding(.top, 4)
    }
}

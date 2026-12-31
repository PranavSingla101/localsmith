import AppKit
import SwiftUI

/// The chat's messages as an AppKit list, so long chats and streaming stay smooth (ARCHITECTURE
/// section 14). New text follows the bottom unless you've scrolled up (UI.md section 6).
struct ChatList: NSViewRepresentable {
    /// The chat shown. Another one opens at its newest message, wherever the last was scrolled.
    var chat: UInt64 = 0
    let rows: [ChatRow]
    /// The room a panel beside the chat takes, or 0.
    var panel: CGFloat = 0
    /// Continue was clicked.
    var resume: () -> Void = {}
    /// Edit and delete on a steering message still waiting.
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    /// "Undo to here" on a message or divider; nil outside a project, where there's no undo.
    var undo: ((UInt64) -> Void)?
    /// Open in Browser on a step that made a web page.
    var openPage: (String) -> Void = { _ in }
    /// The button beside why a task failed, by its words.
    var fix: (String) -> Void = { _ in }

    func makeCoordinator() -> Lister { Lister() }

    func makeNSView(context: Context) -> NSScrollView {
        let table = ListTable()
        let column = NSTableColumn(identifier: .init("row"))
        column.resizingMask = .autoresizingMask
        table.addTableColumn(column)
        table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        table.headerView = nil
        // Rows as wide as the list. The other styles inset them, so text wrapped sooner than it was
        // measured to and lost its last line (23 Dec).
        table.style = .plain
        table.selectionHighlightStyle = .none
        table.backgroundColor = Look.background
        table.intercellSpacing = NSSize(width: 0, height: 0)  // each row's own gap (RowView.gap)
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
        context.coordinator.openPage = openPage
        context.coordinator.fix = fix
        context.coordinator.editSteer = editSteer
        context.coordinator.deleteSteer = deleteSteer
        guard let table = scroll.documentView as? NSTableView else { return }
        // Each row is its own hosting view, which the zoom value doesn't reach, so it's passed on.
        if context.coordinator.zoom != context.environment.zoom {
            context.coordinator.zoom = context.environment.zoom
            table.reloadData()
            table.noteHeightOfRows(withIndexesChanged: IndexSet(integersIn: 0..<table.numberOfRows))
        }
        let other = context.coordinator.chat != chat
        guard other || context.coordinator.rows != rows else { return }
        context.coordinator.chat = chat
        let list = table as? ListTable
        if other || list?.atEnd == true { list?.settling = true }
        context.coordinator.show(rows)
        if list?.settling == true { list?.toEnd() }
        context.coordinator.warm(besides: panel)
    }
}

/// Measures its rows again when its width changes, so text wraps to the new width.
final class ListTable: NSTableView {
    /// The list stays at its newest message, as a chat opens and as rows arrive or the approval
    /// card takes some of its room, until you scroll up. It could open anywhere, and the card left
    /// it stuck above the reply (23 Dec).
    var settling = false

    /// At its newest message, or nearly.
    var atEnd: Bool { (enclosingScrollView?.contentView.bounds.maxY ?? 0) >= frame.height - 40 }

    func toEnd() {
        guard numberOfRows > 0, let clip = enclosingScrollView?.contentView else { return }
        // Not scrollRowToVisible: a last reply taller than the window stayed at its first line.
        let end = frame.height - clip.bounds.height
        clip.scroll(to: NSPoint(x: clip.bounds.minX, y: max(end, 0)))
        enclosingScrollView?.reflectScrolledClipView(clip)
    }

    override func viewDidMoveToSuperview() {
        super.viewDidMoveToSuperview()
        guard let scroll = enclosingScrollView else { return }
        NotificationCenter.default.addObserver(
            self, selector: #selector(scrolled), name: NSScrollView.didLiveScrollNotification, object: scroll)
        NotificationCenter.default.addObserver(
            self, selector: #selector(held), name: NSScrollView.willStartLiveScrollNotification, object: scroll)
        NotificationCenter.default.addObserver(
            self, selector: #selector(letGo), name: NSScrollView.didEndLiveScrollNotification, object: scroll)
        scroll.contentView.postsFrameChangedNotifications = true
        NotificationCenter.default.addObserver(
            self, selector: #selector(resized), name: NSView.frameDidChangeNotification, object: scroll.contentView)
    }

    /// Your fingers are on the trackpad, or the list is still gliding.
    private var holding = false
    private var sliding = false

    /// A new scroll ends a slide back to the end, which would pull against it.
    private func stopSliding() {
        guard sliding, let clip = enclosingScrollView?.contentView else { return }
        sliding = false
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0
            clip.animator().setBoundsOrigin(clip.bounds.origin)
        }
    }

    @objc private func scrolled() {
        stopSliding()
        settling = atEnd
        guard !holding else { return }  // a mouse wheel never says it's done, so wait for a pause
        NSObject.cancelPreviousPerformRequests(withTarget: self, selector: #selector(letGo), object: nil)
        perform(#selector(letGo), with: nil, afterDelay: 0.2)
    }

    @objc private func held() {
        holding = true
        stopSliding()
    }

    /// Nearly at the end counts as at the end, so it goes all the way: the result line is shorter
    /// than "nearly", and a small scroll hid it (23 Dec).
    @objc private func letGo() {
        holding = false
        settling = atEnd
        guard settling, let clip = enclosingScrollView?.contentView else { return }
        let end = max(frame.height - clip.bounds.height, 0)
        guard clip.bounds.minY < end else { return }  // past it, the list springs back by itself
        sliding = true
        NSAnimationContext.runAnimationGroup { context in
            context.duration = 0.15
            clip.animator().setBoundsOrigin(NSPoint(x: clip.bounds.minX, y: end))
        } completionHandler: { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.sliding else { return }
                self.sliding = false
                if self.settling { self.toEnd() }
            }
        }
    }

    @objc private func resized() { if settling { toEnd() } }

    override func keyDown(with event: NSEvent) {
        super.keyDown(with: event)
        settling = atEnd
    }

    /// The room the rows take, with the same space under the last as over the first. As the Tasks
    /// panel opened, macOS gave the list its height from before a line wrapped, so its end, the
    /// result line, was cut off and couldn't be scrolled to (23 Dec).
    private var rowsHeight: CGFloat {
        guard numberOfRows > 0, bounds.width >= 100 else { return 0 }
        return rect(ofRow: numberOfRows - 1).maxY + rect(ofRow: 0).minY
    }

    override func setFrameSize(_ newSize: NSSize) {
        let widthChanged = newSize.width != frame.width
        super.setFrameSize(NSSize(width: newSize.width, height: max(newSize.height, rowsHeight)))
        if widthChanged, numberOfRows > 0 {
            NSAnimationContext.runAnimationGroup { context in
                context.duration = 0
                noteHeightOfRows(withIndexesChanged: IndexSet(integersIn: 0..<numberOfRows))
            }
        }
        if settling { toEnd() }
    }
}

@MainActor final class Lister: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    var rows: [ChatRow] = []
    var chat: UInt64?
    var resume: () -> Void = {}
    var openPage: (String) -> Void = { _ in }
    var fix: (String) -> Void = { _ in }
    var undo: ((UInt64) -> Void)?
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    var zoom: Double = 1
    weak var table: NSTableView?
    /// Measuring rows ahead for a panel (ChatWarm.swift).
    var warming: Task<Void, Never>?
    /// Rows whose thinking is open, kept here so a row keeps it while the reply streams.
    private(set) var open: Set<String> = []
    /// Measured heights by row, width and thinking open, so a long chat isn't measured again on
    /// every streamed word; only the rows that changed are. Kept for every chat while the app runs:
    /// measuring a chat again each time it was opened held up the click (23 Dec).
    private(set) static var measured: [Key: CGFloat] = [:]
    /// Measures them all; a new one for each row took longer.
    private static let ruler = NSHostingController(rootView: AnyView(EmptyView()))

    struct Key: Hashable {
        let id: String
        let row: Int
        let gap: CGFloat
        let width: Int
        let open: Bool
        let zoom: Double
    }

    func numberOfRows(in tableView: NSTableView) -> Int { rows.count }

    /// New rows. Only rows that changed are drawn again, and rows added at the end are inserted,
    /// so the others keep their views: a click on a button can't land on a view that's being
    /// replaced, and a streamed word doesn't redraw the whole chat. Anything else reloads.
    func show(_ new: [ChatRow]) {
        let old = rows
        rows = new
        guard let table else { return }
        let kept = old.count <= new.count && zip(old, new).allSatisfy { $0.id == $1.id }
        guard kept, table.numberOfRows == old.count else { return table.reloadData() }
        let changed = IndexSet(old.indices.filter { old[$0] != new[$0] })
        for i in changed { redraw(i) }
        if !changed.isEmpty { table.noteHeightOfRows(withIndexesChanged: changed) }
        if new.count > old.count { table.insertRows(at: IndexSet(old.count..<new.count), withAnimation: []) }
    }

    /// Puts a row's new content in its view, if it has one on screen; one off screen is made when
    /// it scrolls in.
    private func redraw(_ row: Int) {
        let view = table?.view(atColumn: 0, row: row, makeIfNecessary: false) as? NSHostingView<AnyView>
        view?.rootView = pinned(row)
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        if let reused = tableView.makeView(withIdentifier: Lister.rowID, owner: nil) as? NSHostingView<AnyView> {
            reused.rootView = pinned(row)
            return reused
        }
        let made = NSHostingView(rootView: pinned(row))
        made.identifier = Lister.rowID
        made.clipsToBounds = true  // an opening row shows its text as it grows, not over the next
        return made
    }

    private static let rowID = NSUserInterfaceItemIdentifier("row")

    /// The row's height at the table's width: a reply that wraps gets a row tall enough for all of
    /// its lines (the automatic height measured one line, so long replies were cut off, 7 Dec).
    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat {
        // Not laid out yet: every row would be measured at a width it never has.
        tableView.bounds.width < 200 ? 20 : height(of: row, width: tableView.bounds.width)
    }

    func height(of row: Int, width: CGFloat) -> CGFloat {
        let r = rows[row]
        let width = min(width, Look.column + 80)  // a wider list only has wider margins
        let key = Key(
            id: r.id, row: r.hashValue, gap: gap(row), width: Int(width.rounded()), open: open.contains(r.id),
            zoom: zoom)
        if let h = Lister.measured[key] { return h }
        Lister.ruler.rootView = zoomed(row)
        let fits = Lister.ruler.sizeThatFits(in: CGSize(width: max(width, 1), height: .greatestFiniteMagnitude))
        let h = max(ceil(fits.height), 1)
        if Lister.measured.count > 4000 { Lister.measured.removeAll() }
        Lister.measured[key] = h
        return h
    }

    /// Opens or closes a row's thinking or evidence, kept here so it stays open while the reply
    /// streams, and tells the table the row's height changed.
    /// Opening grows the row smoothly with its text already there; closing shrinks the row first
    /// and drops the text after, so nothing jumps (it opened and closed in one step, 19 Dec).
    func toggle(_ id: String) {
        (table as? ListTable)?.settling = false  // what you opened stays where it is
        let opening = open.remove(id) == nil
        if opening { open.insert(id) }
        guard let i = rows.firstIndex(where: { $0.id == id }) else { return }
        if opening { redraw(i) }
        NSAnimationContext.runAnimationGroup { context in
            context.duration = Lister.slide
            context.timingFunction = CAMediaTimingFunction(name: .easeInEaseOut)
            table?.noteHeightOfRows(withIndexesChanged: [i])
        } completionHandler: { [weak self] in
            if !opening, let self, !self.open.contains(id), let j = self.rows.firstIndex(where: { $0.id == id }) {
                self.redraw(j)
            }
        }
    }

    /// How long a row takes to open or close.
    static let slide: TimeInterval = 0.2

    /// The row as the table shows it: at its full height, held to the top. While a row opens or
    /// closes it is shorter than its text, and a hosting view would centre and squeeze it. The zero
    /// minimum lets the frame be that short; without it the text sat centred and jumped (22 Dec).
    func pinned(_ row: Int) -> AnyView {
        AnyView(
            zoomed(row).fixedSize(horizontal: false, vertical: true)
                .frame(minHeight: 0, maxHeight: .infinity, alignment: .top))
    }

    /// The row with the window's base font and zoom, which a hosting view doesn't inherit.
    private func zoomed(_ row: Int) -> AnyView {
        AnyView(view(for: row).zfont(.body).environment(\.zoom, zoom))
    }

    /// The space above a row: steps in a run sit close, like one list; anything else gets room
    /// (each row had the same 14-point gap, so steps were far apart and replies looked cramped, 19 Dec).
    func gap(_ row: Int) -> CGFloat {
        guard row > 0 else { return 0 }
        if case .step = rows[row], case .step = rows[row - 1] { return 4 }
        if case .thinking = rows[row - 1], case .agent = rows[row] { return 12 }
        return 16
    }

    private func view(for row: Int) -> RowView {
        let r = rows[row]
        return RowView(
            row: r, gap: gap(row), thinkingOpen: open.contains(r.id), resume: { [weak self] in self?.resume() },
            undo: undo, editSteer: { [weak self] in self?.editSteer($0) },
            deleteSteer: { [weak self] in self?.deleteSteer($0) },
            openPage: { [weak self] in self?.openPage($0) }, fix: { [weak self] in self?.fix($0) },
            toggle: { [weak self] in self?.toggle(r.id) })
    }
}

/// One row, centred in the chat column (Look.column). Text wraps; nothing in a row is cut short.
struct RowView: View {
    let row: ChatRow
    /// The space above the row (Lister.gap).
    var gap: CGFloat = 0
    /// The row's thinking or evidence is open.
    var thinkingOpen = false
    var resume: () -> Void = {}
    var undo: ((UInt64) -> Void)?
    var editSteer: (UInt64) -> Void = { _ in }
    var deleteSteer: (UInt64) -> Void = { _ in }
    var openPage: (String) -> Void = { _ in }
    var fix: (String) -> Void = { _ in }
    /// Opens or closes the row's thinking or evidence.
    var toggle: () -> Void = {}
    /// The pointer is over your message or a reply: Undo and Copy show only then, like Claude's
    /// message actions.
    @State private var hovering = false

    var body: some View {
        content.frame(maxWidth: Look.column, alignment: .leading).padding(.horizontal, 40).padding(.top, gap)
            .frame(maxWidth: .infinity)
    }

    @ViewBuilder private var content: some View {
        switch row {
        case .you(let id, let text):
            HStack(alignment: .top) {
                Spacer(minLength: 80)
                VStack(alignment: .trailing, spacing: 4) {
                    wrapping(text).reading().padding(.horizontal, 14).padding(.vertical, 9)
                        .background(Color(Look.card), in: .rect(cornerRadius: 14))
                        .accessibilityLabel("You: \(text)")
                    if let undo {
                        Button("↶ Undo to here") { undo(id) }.buttonStyle(.plain).zfont(.caption)
                            .foregroundStyle(Color(Look.quiet))
                            .help("Shows what would change, then puts files back as they were before this message")
                            .opacity(hovering ? 1 : 0)  // keeps its room, so rows don't move
                    }
                }
            }
            .onHover { hovering = $0 }
        case .steer(let id, let text, let waiting):
            HStack(alignment: .top) {
                Spacer(minLength: 80)
                VStack(alignment: .trailing, spacing: 4) {
                    wrapping(text).reading().padding(.horizontal, 14).padding(.vertical, 9)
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
        case .thinking(_, let text):
            ThinkingView(text: text, open: thinkingOpen, toggle: toggle)
        case .agent(_, let text):
            HStack(alignment: .top, spacing: 8) {
                MarkdownText(text: text).frame(maxWidth: .infinity, alignment: .leading)
                CopyButton(text: text, name: "Copy reply", showing: hovering)
            }
            .contentShape(.rect).onHover { hovering = $0 }
        case .divider(let id, let text, let canUndo):
            HStack {
                line
                Text(text).zfont(.caption).foregroundStyle(Color(Look.quiet))
                if canUndo, let undo {
                    Button("Undo the undo") { undo(id) }.buttonStyle(.plain).zfont(.caption)
                }
                line
            }
        case .state(_, let text, let problem, let button):
            HStack(alignment: .firstTextBaseline, spacing: 12) {
                wrapping(text).zfont(.callout).foregroundStyle(Color(problem ? Look.red : Look.quiet))
                if let button { Button(button) { fix(button) } }
            }
        case .step(_, let text, let problem, let tool, let state, let page):
            HStack(alignment: .top, spacing: 10) {
                StepLine(text: text, problem: problem, tool: tool, state: state, open: thinkingOpen, toggle: toggle)
                if let page { OpenPageButton { openPage(page) } }
            }
        case .resume:
            Button("Continue", action: resume).accessibilityHint("Sends “Continue” as your message")
        case .evidence(_, let line, let details, let red):
            EvidenceView(line: line, details: details, red: red, open: thinkingOpen, toggle: toggle)
        }
    }

    private func wrapping(_ text: String) -> some View {
        Text(text).textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
    }

    private var line: some View { Rectangle().fill(Color(Look.lines)).frame(height: 1) }
}

/// The model's thinking, folded to one word. The word starts where the reply's text does and the
/// arrow follows it, as in Claude Code: an arrow in front sat off the text's edge (22 Dec).
struct ThinkingView: View {
    let text: String
    /// Held by the list, so it stays open while a reply streams and the row grows to fit.
    var open = false
    var toggle: () -> Void = {}
    @State private var hovering = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button(action: toggle) {
                HStack(spacing: 5) {
                    Text("Thinking")
                    Image(systemName: open ? "chevron.down" : "chevron.right")
                        .zfont(.caption2, weight: .semibold).frame(width: 12, height: 12)
                }
                .foregroundStyle(Color(hovering ? Look.text : Look.quiet))
                .contentShape(.rect)
            }
            .buttonStyle(.plain).onHover { hovering = $0 }
            .accessibilityLabel("Thinking").accessibilityValue(open ? "open" : "closed")
            if open { MarkdownText(text: text, size: 13).foregroundStyle(Color(Look.quiet)) }
        }
    }
}

/// The app's evidence line: one line, opened to list each file and command. Marked as the
/// app's, so it can't be mistaken for the model's words.
struct EvidenceView: View {
    let line: String
    let details: [String]
    /// The parts that went wrong. The whole line was red, "No check was run" too, for one command
    /// the model had already fixed (23 Dec).
    let red: [String]
    /// Held by the list, so it stays open while a reply streams and the row grows to fit.
    var open = false
    var toggle: () -> Void = {}

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Button(action: toggle) {
                Text(EvidenceView.coloured("\(details.isEmpty ? "" : open ? "▾ " : "▸ ")\(line)", red: red))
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

    /// The line in grey, with only what went wrong in red.
    static func coloured(_ line: String, red: [String]) -> AttributedString {
        var text = AttributedString(line)
        text.foregroundColor = Color(Look.quiet)
        for part in red {
            if let range = text.range(of: part) { text[range].foregroundColor = Color(Look.red) }
        }
        return text
    }
}

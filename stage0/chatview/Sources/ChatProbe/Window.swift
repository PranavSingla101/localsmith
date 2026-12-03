// The window: a long AppKit list for the chat, a message box under it, and a stream of 30 tokens a second.
import AppKit

final class Row: NSTableCellView {
    let field = NSTextField(wrappingLabelWithString: "")
    override init(frame: NSRect) {
        super.init(frame: frame)
        field.isSelectable = true; field.drawsBackground = false; field.isBordered = false
        field.cell?.wraps = true; field.cell?.lineBreakMode = .byWordWrapping
        addSubview(field)
    }
    required init?(coder: NSCoder) { fatalError() }
    override func layout() {
        super.layout()
        let w = Chat.columnWidth(bounds.width)
        field.frame = NSRect(x: (bounds.width - w) / 2, y: Chat.pad, width: w, height: bounds.height - 2 * Chat.pad)
    }
}

final class Chat: NSObject, NSTableViewDataSource, NSTableViewDelegate {
    static let pad: CGFloat = 8
    static func columnWidth(_ table: CGFloat) -> CGFloat { min(Look.column, max(200, table - 48)) }

    var messages: [Message]
    let table = NSTableView(), scroll = NSScrollView()
    private let sizer = NSTextFieldCell()
    var follow = true                                   // new text follows the bottom, unless you've scrolled up
    var onAppend: ((Double) -> Void)?                   // how long each token took on the main thread, in ms

    init(_ messages: [Message]) {
        self.messages = messages
        super.init()
        sizer.wraps = true; sizer.lineBreakMode = .byWordWrapping
        let col = NSTableColumn(identifier: .init("m")); col.resizingMask = .autoresizingMask
        table.addTableColumn(col); table.headerView = nil; table.backgroundColor = Look.background
        table.selectionHighlightStyle = .none; table.intercellSpacing = .zero; table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
        table.dataSource = self; table.delegate = self
        if ProcessInfo.processInfo.environment["PROBE_FLAT"] == "1" { table.wantsLayer = true; table.canDrawSubviewsIntoLayer = true }   // rows drawn into one layer
        scroll.documentView = table; scroll.hasVerticalScroller = true; scroll.drawsBackground = true; scroll.backgroundColor = Look.background
        NotificationCenter.default.addObserver(self, selector: #selector(scrolled), name: NSView.boundsDidChangeNotification, object: scroll.contentView)
        scroll.contentView.postsBoundsChangedNotifications = true
    }

    func numberOfRows(in tableView: NSTableView) -> Int { messages.count }

    func tableView(_ tableView: NSTableView, heightOfRow row: Int) -> CGFloat {
        let m = messages[row], w = Chat.columnWidth(tableView.bounds.width)
        if let h = m.heights[w] { return h }
        sizer.attributedStringValue = m.drawn()
        let h = ceil(sizer.cellSize(forBounds: NSRect(x: 0, y: 0, width: w, height: 1e7)).height) + 2 * Chat.pad
        m.heights = [w: h]
        return h
    }

    func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int) -> NSView? {
        let v = (tableView.makeView(withIdentifier: .init("row"), owner: nil) as? Row) ?? { let r = Row(frame: .zero); r.identifier = .init("row"); return r }()
        v.field.attributedStringValue = messages[row].drawn()
        return v
    }

    var atBottom: Bool {
        let clip = scroll.contentView
        return clip.bounds.maxY >= table.frame.height - 30
    }

    @objc func scrolled() { follow = atBottom }

    func toBottom() {
        let clip = scroll.contentView
        clip.scroll(to: NSPoint(x: 0, y: max(0, table.frame.height - clip.bounds.height)))
        scroll.reflectScrolledClipView(clip)
    }

    /// One streamed token, as the core would send it.
    func append(_ token: String) {
        let t = CACurrentMediaTime(), keep = follow
        let last = messages.count - 1
        messages[last].text += token; messages[last].heights = [:]
        table.noteHeightOfRows(withIndexesChanged: IndexSet(integer: last))
        if let v = table.view(atColumn: 0, row: last, makeIfNecessary: false) as? Row { v.field.attributedStringValue = messages[last].drawn() }
        if keep { toBottom() }
        follow = keep
        onAppend?((CACurrentMediaTime() - t) * 1000)
    }

    /// A new message after the streamed one ends.
    func newMessage(_ m: Message) {
        let keep = follow
        messages.append(m); table.insertRows(at: IndexSet(integer: messages.count - 1))
        if keep { toBottom() }
        follow = keep
    }
}

final class Box: NSObject, NSTextViewDelegate {
    let view = NSView(), scroll = NSScrollView(), text = NSTextView()
    var height: NSLayoutConstraint!
    override init() {
        super.init()
        view.wantsLayer = true; view.layer?.backgroundColor = Look.card.cgColor; view.layer?.cornerRadius = 12
        text.font = Look.body; text.textColor = Look.text; text.backgroundColor = Look.card; text.insertionPointColor = Look.text
        text.isRichText = false; text.delegate = self; text.textContainerInset = NSSize(width: 8, height: 10)
        text.isVerticallyResizable = true; text.autoresizingMask = .width
        scroll.documentView = text; scroll.drawsBackground = false; scroll.hasVerticalScroller = true
        scroll.translatesAutoresizingMaskIntoConstraints = false; view.addSubview(scroll)
        NSLayoutConstraint.activate([scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 6), scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -6),
                                     scroll.topAnchor.constraint(equalTo: view.topAnchor), scroll.bottomAnchor.constraint(equalTo: view.bottomAnchor)])
    }
    /// One line, growing to about 8.
    func textDidChange(_ notification: Notification) { fit() }
    func fit() {
        guard let lm = text.layoutManager, let tc = text.textContainer else { return }
        lm.ensureLayout(for: tc)
        let line = Look.body.ascender - Look.body.descender + Look.body.leading
        height.constant = min(8 * line, max(line, lm.usedRect(for: tc).height)) + 20
    }
}

func makeWindow(chat: Chat, box: Box) -> NSWindow {
    let w = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 1200, height: 820), styleMask: [.titled, .closable, .resizable, .miniaturizable], backing: .buffered, defer: false)
    w.title = "Localsmith · chat screen probe (Stage 0.6)"; w.appearance = NSAppearance(named: .darkAqua); w.backgroundColor = Look.background
    let root = NSView(); w.contentView = root
    chat.scroll.translatesAutoresizingMaskIntoConstraints = false; box.view.translatesAutoresizingMaskIntoConstraints = false
    root.addSubview(chat.scroll); root.addSubview(box.view)
    box.height = box.view.heightAnchor.constraint(equalToConstant: 44)
    let boxW = box.view.widthAnchor.constraint(equalToConstant: Look.column); boxW.priority = .defaultHigh
    NSLayoutConstraint.activate([
        chat.scroll.leadingAnchor.constraint(equalTo: root.leadingAnchor), chat.scroll.trailingAnchor.constraint(equalTo: root.trailingAnchor),
        chat.scroll.topAnchor.constraint(equalTo: root.topAnchor), chat.scroll.bottomAnchor.constraint(equalTo: box.view.topAnchor, constant: -10),
        box.view.centerXAnchor.constraint(equalTo: root.centerXAnchor), boxW, box.view.widthAnchor.constraint(lessThanOrEqualTo: root.widthAnchor, constant: -48),
        box.view.bottomAnchor.constraint(equalTo: root.bottomAnchor, constant: -20), box.height])
    w.center()
    return w
}

/// Made-up model output: prose with the odd line break, at a steady rate.
struct Stream {
    var r = Seeded(s: 99), inMessage = 0
    mutating func token() -> (String, Bool) {
        inMessage += 1
        if inMessage >= 400 { inMessage = 0; return ("", true) }        // the message ends; a new one starts
        let w = r.pick(Words.prose)
        return (r.int(40) == 0 ? ".\n\n" + w.capitalized : " " + w, false)
    }
}

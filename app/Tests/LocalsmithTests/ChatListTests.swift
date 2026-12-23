import AppKit
import SwiftUI
import Testing

@testable import Localsmith

/// The reply from 7 Dec that showed only its first line: 266 characters.
private let long =
    "I don't have access to the specific system prompt text that was provided to me. However, I can tell you "
    + "that my instructions are to act as **Localsmith**, a helpful assistant specifically designed to help "
    + "you with tasks, settings, and information regarding your Mac."

@MainActor private func lister(_ rows: [ChatRow]) -> (Lister, NSTableView) {
    let l = Lister()
    l.rows = rows
    let table = NSTableView(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
    l.table = table
    return (l, table)
}

@MainActor @Test func aLongReplyGetsARowTallEnoughForEveryLine() {
    let (l, table) = lister([.agent(id: 1, text: "OK"), .agent(id: 2, text: long)])
    let one = l.tableView(table, heightOfRow: 0)
    let wrapped = l.tableView(table, heightOfRow: 1)
    #expect(one > 0)
    #expect(wrapped >= one * 2.5, "\(wrapped) for 266 characters at 600 points, one line is \(one)")
}

@MainActor @Test func aNarrowerWindowMakesTheRowTaller() {
    let (l, _) = lister([.agent(id: 1, text: long), .you(id: 2, text: long)])
    for row in 0..<2 {
        #expect(l.height(of: row, width: 450) > l.height(of: row, width: 1200), "row \(row)")
    }
}

@MainActor @Test func openThinkingMakesItsRowTaller() {
    let (l, _) = lister([.thinking(id: 1, text: long)])
    let shut = l.height(of: 0, width: 600)
    l.toggle("h1")
    #expect(l.open == ["h1"])
    #expect(l.height(of: 0, width: 600) > shut * 2)
    l.toggle("h1")
    #expect(l.height(of: 0, width: 600) == shut)
}

@MainActor @Test func aStreamingReplyIsMeasuredAgainAsItGrows() {
    let (l, _) = lister([.agent(id: 1, text: "I don't")])
    let start = l.height(of: 0, width: 600)
    l.rows = [.agent(id: 1, text: long)]
    #expect(l.height(of: 0, width: 600) > start * 2)
}

/// A table showing the lister's rows, as the chat screen has it.
@MainActor private func shown(_ rows: [ChatRow]) -> (Lister, ListTable, NSScrollView) {
    let l = Lister()
    l.rows = rows
    let table = ListTable()
    let column = NSTableColumn(identifier: .init("row"))
    column.resizingMask = .autoresizingMask
    table.addTableColumn(column)
    table.columnAutoresizingStyle = .uniformColumnAutoresizingStyle
    table.dataSource = l
    table.delegate = l
    l.table = table
    let scroll = NSScrollView(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
    scroll.documentView = table
    table.sizeLastColumnToFit()
    table.reloadData()
    return (l, table, scroll)
}

@MainActor @Test func theTableUsesTheseHeightsAndFollowsItsWidth() {
    let (l, table, scroll) = shown([.agent(id: 1, text: "OK"), .agent(id: 2, text: long)])
    defer { withExtendedLifetime(l) {} }  // the table holds its data source weakly
    let wide = table.rect(ofRow: 1).height
    #expect(table.bounds.width >= 590, "the table fills the scroll view: \(table.bounds.width)")
    #expect(wide >= table.rect(ofRow: 0).height * 2.5, "\(wide)")
    scroll.setFrameSize(NSSize(width: 400, height: 400))
    scroll.tile()
    table.sizeLastColumnToFit()
    #expect(table.bounds.width <= 410, "\(table.bounds.width)")
    #expect(table.rect(ofRow: 1).height > wide, "measured again at the new width")
}

@MainActor @Test func aStreamedWordRedrawsOnlyItsRowAndKeepsTheOthersViews() {
    let (l, table, _) = shown([.you(id: 1, text: "Fix it"), .agent(id: 2, text: "I'll")])
    let views = (0..<2).map { table.view(atColumn: 0, row: $0, makeIfNecessary: true) }
    let short = table.rect(ofRow: 1).height
    l.show([
        .you(id: 1, text: "Fix it"), .agent(id: 2, text: long),
        .step(id: 3, text: "Read a.py", problem: false),
    ])
    #expect(table.numberOfRows == 3, "the new row is added at the end")
    #expect(table.view(atColumn: 0, row: 0, makeIfNecessary: false) === views[0], "your message keeps its view")
    #expect(
        table.view(atColumn: 0, row: 1, makeIfNecessary: false) === views[1],
        "the reply's view is updated, not replaced")
    #expect(table.rect(ofRow: 1).height - l.gap(1) > (short - l.gap(1)) * 2, "and its row grows")
    l.show([.agent(id: 2, text: "OK")])
    #expect(table.numberOfRows == 1, "rows taken away: the whole list is read again")
}

@MainActor @Test func openEvidenceStaysOpenAndItsRowGrows() {
    let details = (1...6).map { "src/file\($0).py edited" }
    let (l, table, _) = shown([.evidence(id: 4, line: "6 files changed", details: details, red: [])])
    let shut = table.rect(ofRow: 0).height
    l.toggle("e4")
    #expect(table.rect(ofRow: 0).height > shut * 3, "the table is told the row grew")
    l.show([.evidence(id: 4, line: "6 files changed · 1 command", details: details, red: [])])
    #expect(l.open.contains("e4") && table.rect(ofRow: 0).height > shut * 3, "still open after the row changes")
}

@MainActor @Test func stepsInARunSitCloseAndOtherRowsGetRoom() {
    let l = Lister()
    l.rows = [
        .you(id: 1, text: "explain"), .step(id: 2, text: "Read A", problem: false),
        .step(id: 3, text: "Read B", problem: false), .agent(id: 4, text: "Sure"),
    ]
    #expect(l.gap(0) == 0)
    #expect(l.gap(1) == 16, "the first step is set off from your message")
    #expect(l.gap(2) == 4, "the next step sits close")
    #expect(l.gap(3) == 16, "the reply gets room")
    l.rows = [.thinking(id: 4, text: "Hm"), .agent(id: 4, text: "Sure")]
    #expect(l.gap(1) == 12, "thinking sits with its reply")
}

/// The first inked point from the left and from the top of a view drawn at this size.
@MainActor private func ink(_ view: some View, height: CGFloat) throws -> (x: Int, y: Int) {
    let host = NSHostingView(rootView: view)
    host.frame = NSRect(x: 0, y: 0, width: 600, height: height)
    host.layoutSubtreeIfNeeded()
    let map = try #require(
        NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: 600, pixelsHigh: Int(height), bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0))
    host.cacheDisplay(in: host.bounds, to: map)
    let inked = (0..<Int(height)).flatMap { y in (0..<600).map { (x: $0, y: y) } }
        .filter { (map.colorAt(x: $0.x, y: $0.y)?.alphaComponent ?? 0) > 0.3 }
    return (try #require(inked.map(\.x).min()), try #require(inked.map(\.y).min()))
}

@MainActor @Test func thinkingStartsAtTheRepliesEdge() throws {
    let word = try ink(RowView(row: .thinking(id: 1, text: "Hm")), height: 30)
    let reply = try ink(RowView(row: .agent(id: 1, text: "This")), height: 30)
    #expect(abs(word.x - reply.x) <= 1, "\(word.x) and \(reply.x)")
}

@MainActor @Test func aRowShorterThanItsTextIsHeldToTheTop() throws {
    let (l, _) = lister([.thinking(id: 1, text: long)])
    l.toggle("h1")
    let full = try ink(l.pinned(0), height: l.height(of: 0, width: 600))
    let sliding = try ink(l.pinned(0), height: 30)
    #expect(sliding.y == full.y, "part open it starts at \(sliding.y), fully open at \(full.y)")
}

/// 23 Dec: a chat opened wherever the last one was scrolled, or at the top of a long last reply.
@MainActor @Test func anotherChatOpensAtItsEndAndStaysThereUntilYouScroll() throws {
    let tall = Array(repeating: long, count: 40).joined(separator: "\n\n")
    func list(_ chat: UInt64) -> ChatList {
        ChatList(chat: chat, rows: [.you(id: chat * 10, text: "hi \(chat)"), .agent(id: chat * 10, text: tall)])
    }
    let host = NSHostingView(rootView: list(1))
    host.frame = NSRect(x: 0, y: 0, width: 600, height: 400)
    host.layoutSubtreeIfNeeded()
    func find(_ v: NSView) -> ListTable? { v as? ListTable ?? v.subviews.lazy.compactMap(find).first }
    let table = try #require(find(host))
    let scroll = try #require(table.enclosingScrollView)
    func fromEnd() -> CGFloat { abs(table.frame.height - scroll.contentView.bounds.maxY) }
    #expect(table.frame.height > 1000 && fromEnd() < 2, "\(fromEnd()) from the end")
    scroll.contentView.scroll(to: .zero)
    NotificationCenter.default.post(name: NSScrollView.didLiveScrollNotification, object: scroll)
    host.frame.size.width = 500
    host.layoutSubtreeIfNeeded()
    #expect(fromEnd() > 500, "you scrolled up, so it stays there")
    host.rootView = list(2)
    host.layoutSubtreeIfNeeded()
    #expect(fromEnd() < 2, "\(fromEnd()) from the end of the other chat")
}

@MainActor @Test func aRowMeasuredOnceIsntMeasuredAgainWhenItsChatIsOpenedAgain() {
    let row = ChatRow.agent(id: 77, text: long + " once")
    let first = lister([row]).0.height(of: 0, width: 640)
    let count = Lister.measured.count
    #expect(lister([row]).0.height(of: 0, width: 640) == first && Lister.measured.count == count)
    let (l, _) = lister([.agent(id: 78, text: long)])
    #expect(l.tableView(NSTableView(frame: .zero), heightOfRow: 0) == 20 && Lister.measured.count == count)
}

/// 23 Dec: a script the model ran filled the whole chat.
@MainActor @Test func aLongCommandIsOneLineUntilYouClickIt() {
    let script = "Run cd a && python3 - <<'EOF'\n" + (1...60).map { "x = \($0)" }.joined(separator: "\n") + "\nEOF"
    func step(_ text: String, _ state: StepState = .done) -> ChatRow {
        .step(id: 1, text: text, problem: state == .failed, tool: "run_command", state: state)
    }
    let (l, _) = lister([step(script), step("Run make test"), step(script + " · needs you", .waiting)])
    #expect(l.height(of: 0, width: 1000) - l.gap(0) <= l.height(of: 1, width: 1000) - l.gap(1) + 3)
    #expect(l.height(of: 2, width: 1000) > l.height(of: 1, width: 1000) + 10, "needs you still shows")
    l.toggle("t1")
    #expect(l.height(of: 0, width: 1000) > 600, "every line of it")
}

@Test func aStepsCommandIsToldFromHowItEnded() throws {
    let failed = try #require(StepLine.command("Run a\nb · failed: open can't work here", tool: "run_command"))
    #expect(failed.command == "a\nb" && failed.after == "failed: open can't work here")
    let inside = try #require(StepLine.command("Run echo 'x · y\nz'", tool: "run_command"))
    #expect(inside.command == "echo 'x · y\nz'" && inside.after.isEmpty, "a dot in the command isn't its end")
    #expect(StepLine.command("Read a.py · 3 lines", tool: "read_file") == nil)
    #expect(StepLine.folded("make test") == nil && StepLine.folded("a\nb") == "a")
    #expect(StepLine.folded(String(repeating: "x", count: 200)) != nil, "one long line folds too")
}

/// 23 Dec: the approval card takes some of the chat's room, and the chat stopped following there.
@MainActor @Test func theChatStillFollowsAfterACardTakesItsRoom() throws {
    let tall = Array(repeating: long, count: 20).joined(separator: "\n\n")
    let first: [ChatRow] = [.you(id: 1, text: "hi"), .agent(id: 1, text: tall)]
    let host = NSHostingView(rootView: ChatList(chat: 1, rows: first))
    host.frame = NSRect(x: 0, y: 0, width: 600, height: 600)
    host.layoutSubtreeIfNeeded()
    func find(_ v: NSView) -> ListTable? { v as? ListTable ?? v.subviews.lazy.compactMap(find).first }
    let table = try #require(find(host))
    let scroll = try #require(table.enclosingScrollView)
    func fromEnd() -> CGFloat { abs(table.frame.height - scroll.contentView.bounds.maxY) }
    func say(_ n: Int) {
        host.rootView = ChatList(chat: 1, rows: first + (2...n).map { .agent(id: UInt64($0), text: long) })
        host.layoutSubtreeIfNeeded()
    }
    NotificationCenter.default.post(name: NSScrollView.didLiveScrollNotification, object: scroll)
    host.frame.size.height = 350
    host.layoutSubtreeIfNeeded()
    #expect(fromEnd() < 2, "\(fromEnd()) from the end with the card up")
    say(3)
    #expect(fromEnd() < 2, "\(fromEnd()) from the end after more")
    scroll.contentView.scroll(to: .zero)
    NotificationCenter.default.post(name: NSScrollView.didLiveScrollNotification, object: scroll)
    say(4)
    #expect(fromEnd() > 500, "you scrolled up, so it stays")
}

/// 23 Dec: a small scroll hid the whole result line, and the chat still counted as at its end.
@MainActor @Test func aSmallScrollNearTheEndGoesBackSoTheResultLineShows() async throws {
    let tall = Array(repeating: long, count: 20).joined(separator: "\n\n")
    let rows: [ChatRow] = [
        .agent(id: 1, text: tall), .evidence(id: 1, line: "3 files changed · Tests passed", details: ["a"], red: []),
    ]
    let host = NSHostingView(rootView: ChatList(chat: 1, rows: rows))
    let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 600, height: 400), styleMask: .borderless, backing: .buffered,
        defer: false)
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    func find(_ v: NSView) -> ListTable? { v as? ListTable ?? v.subviews.lazy.compactMap(find).first }
    let table = try #require(find(host))
    let scroll = try #require(table.enclosingScrollView)
    func fromEnd() -> CGFloat { table.frame.height - scroll.contentView.bounds.maxY }
    func tell(_ name: NSNotification.Name) { NotificationCenter.default.post(name: name, object: scroll) }
    func move(up: CGFloat) {
        table.toEnd()
        scroll.contentView.scroll(to: NSPoint(x: 0, y: scroll.contentView.bounds.minY - up))
        tell(NSScrollView.didLiveScrollNotification)
    }
    func settled() async throws -> Bool {
        for _ in 0..<40 where fromEnd() > 1 { try await Task.sleep(for: .milliseconds(50)) }
        return fromEnd() <= 1
    }
    #expect(table.rect(ofRow: 1).height < 40, "the result line is shorter than nearly at the end")
    tell(NSScrollView.willStartLiveScrollNotification)
    move(up: 30)
    try await Task.sleep(for: .milliseconds(400))
    #expect(fromEnd() > 25, "it doesn't move under your fingers")
    tell(NSScrollView.didEndLiveScrollNotification)
    #expect(try await settled(), "\(fromEnd()) from the end after you let go")
    move(up: 30)
    #expect(try await settled(), "\(fromEnd()) from the end after a mouse wheel stops")
    for _ in 0..<3 {
        move(up: 30)
        for _ in 0..<200 where fromEnd() > 29 { try await Task.sleep(for: .milliseconds(5)) }  // sliding back
        move(up: 120)
        try await Task.sleep(for: .milliseconds(400))
        #expect(fromEnd() > 100, "you scrolled up to read, so it stays: \(fromEnd())")
    }
}

/// 23 Dec: macOS gave the list an old height as the Tasks panel opened, cutting off its last line.
@MainActor @Test func theListIsNeverShorterThanItsRows() async throws {
    let rows: [ChatRow] =
        (1...30).map { .agent(id: $0, text: long) } + [
            .evidence(id: 99, line: "3 files changed · Tests passed", details: ["a", "b"], red: [])
        ]
    let (l, table, _) = shown(rows)
    func end() -> CGFloat { table.rect(ofRow: 30).maxY }
    let right = table.frame.height
    #expect(right >= end())
    table.setFrameSize(NSSize(width: table.frame.width, height: right - 24))
    #expect(table.frame.height == right, "\(table.frame.height), and its rows end at \(end())")
    l.toggle("e99")
    try await Task.sleep(for: .milliseconds(400))
    #expect(table.frame.height > right + 20)
    l.toggle("e99")
    try await Task.sleep(for: .milliseconds(400))
    #expect(table.frame.height == right, "no empty room is left after closing: \(table.frame.height)")
    l.show(Array(rows.prefix(20)))
    table.layoutSubtreeIfNeeded()
    #expect(table.frame.height < right - 100, "nor after rows go: \(table.frame.height)")
}

import AppKit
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
    let (l, table) = lister([.agent(id: 1, text: "OK", thinking: nil), .agent(id: 2, text: long, thinking: nil)])
    let one = l.tableView(table, heightOfRow: 0)
    let wrapped = l.tableView(table, heightOfRow: 1)
    #expect(one > 0)
    #expect(wrapped >= one * 2.5, "\(wrapped) for 266 characters at 600 points, one line is \(one)")
}

@MainActor @Test func aNarrowerWindowMakesTheRowTaller() {
    let (l, _) = lister([.agent(id: 1, text: long, thinking: nil), .you(id: 2, text: long)])
    for row in 0..<2 {
        #expect(l.height(of: row, width: 450) > l.height(of: row, width: 1200), "row \(row)")
    }
}

@MainActor @Test func openThinkingMakesItsRowTaller() {
    let (l, _) = lister([.agent(id: 1, text: "OK", thinking: long)])
    let shut = l.height(of: 0, width: 600)
    l.toggle("a1")
    #expect(l.open == ["a1"])
    #expect(l.height(of: 0, width: 600) > shut * 2)
    l.toggle("a1")
    #expect(l.height(of: 0, width: 600) == shut)
}

@MainActor @Test func aStreamingReplyIsMeasuredAgainAsItGrows() {
    let (l, _) = lister([.agent(id: 1, text: "I don't", thinking: nil)])
    let start = l.height(of: 0, width: 600)
    l.rows = [.agent(id: 1, text: long, thinking: nil)]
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
    let (l, table, scroll) = shown([.agent(id: 1, text: "OK", thinking: nil), .agent(id: 2, text: long, thinking: nil)])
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
    let (l, table, _) = shown([.you(id: 1, text: "Fix it"), .agent(id: 2, text: "I'll", thinking: nil)])
    let views = (0..<2).map { table.view(atColumn: 0, row: $0, makeIfNecessary: true) }
    let short = table.rect(ofRow: 1).height
    l.show([
        .you(id: 1, text: "Fix it"), .agent(id: 2, text: long, thinking: nil),
        .step(id: 3, text: "Read a.py", problem: false),
    ])
    #expect(table.numberOfRows == 3, "the new row is added at the end")
    #expect(table.view(atColumn: 0, row: 0, makeIfNecessary: false) === views[0], "your message keeps its view")
    #expect(
        table.view(atColumn: 0, row: 1, makeIfNecessary: false) === views[1],
        "the reply's view is updated, not replaced")
    #expect(table.rect(ofRow: 1).height - l.gap(1) > (short - l.gap(1)) * 2, "and its row grows")
    l.show([.agent(id: 2, text: "OK", thinking: nil)])
    #expect(table.numberOfRows == 1, "rows taken away: the whole list is read again")
}

@MainActor @Test func openEvidenceStaysOpenAndItsRowGrows() {
    let details = (1...6).map { "src/file\($0).py edited" }
    let (l, table, _) = shown([.evidence(id: 4, line: "6 files changed", details: details, problem: false)])
    let shut = table.rect(ofRow: 0).height
    l.toggle("e4")
    #expect(table.rect(ofRow: 0).height > shut * 3, "the table is told the row grew")
    l.show([.evidence(id: 4, line: "6 files changed · 1 command", details: details, problem: false)])
    #expect(l.open.contains("e4") && table.rect(ofRow: 0).height > shut * 3, "still open after the row changes")
}

@MainActor @Test func stepsInARunSitCloseAndOtherRowsGetRoom() {
    let l = Lister()
    l.rows = [
        .you(id: 1, text: "explain"), .step(id: 2, text: "Read A", problem: false),
        .step(id: 3, text: "Read B", problem: false), .agent(id: 4, text: "Sure", thinking: nil),
    ]
    #expect(l.gap(0) == 0)
    #expect(l.gap(1) == 16, "the first step is set off from your message")
    #expect(l.gap(2) == 4, "the next step sits close")
    #expect(l.gap(3) == 16, "the reply gets room")
}

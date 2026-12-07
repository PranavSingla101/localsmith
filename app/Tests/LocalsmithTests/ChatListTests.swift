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
    l.toggleThinking("a1")
    #expect(l.open == ["a1"])
    #expect(l.height(of: 0, width: 600) > shut * 2)
    l.toggleThinking("a1")
    #expect(l.height(of: 0, width: 600) == shut)
}

@MainActor @Test func aStreamingReplyIsMeasuredAgainAsItGrows() {
    let (l, _) = lister([.agent(id: 1, text: "I don't", thinking: nil)])
    let start = l.height(of: 0, width: 600)
    l.rows = [.agent(id: 1, text: long, thinking: nil)]
    #expect(l.height(of: 0, width: 600) > start * 2)
}

@MainActor @Test func theTableUsesTheseHeightsAndFollowsItsWidth() {
    let l = Lister()
    l.rows = [.agent(id: 1, text: "OK", thinking: nil), .agent(id: 2, text: long, thinking: nil)]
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
    let wide = table.rect(ofRow: 1).height
    #expect(table.bounds.width >= 590, "the table fills the scroll view: \(table.bounds.width)")
    #expect(wide >= table.rect(ofRow: 0).height * 2.5, "\(wide)")
    scroll.setFrameSize(NSSize(width: 400, height: 400))
    scroll.tile()
    table.sizeLastColumnToFit()
    #expect(table.bounds.width <= 410, "\(table.bounds.width)")
    #expect(table.rect(ofRow: 1).height > wide, "measured again at the new width")
}

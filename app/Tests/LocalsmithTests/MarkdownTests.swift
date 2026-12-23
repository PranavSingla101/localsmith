import AppKit
import SwiftUI
import Testing

@testable import Localsmith

@Test func aRepliesMarkdownBecomesBlocks() {
    let reply = """
        ## How it works

        You chat with an **agent**.
        It can edit files.

        - **Projects**: chats belong to one
          - nested
        1. first
        2) second
        > a quote
        ---
        ```
        make **test**
        ```
        #nothashtag
        """
    #expect(
        Markdown.blocks(reply) == [
            .heading(level: 2, text: "How it works"),
            .paragraph("You chat with an **agent**.\nIt can edit files."),
            .bullet(indent: 0, text: "**Projects**: chats belong to one"),
            .bullet(indent: 1, text: "nested"),
            .numbered(indent: 0, number: "1.", text: "first"),
            .numbered(indent: 0, number: "2.", text: "second"),
            .quote("a quote"),
            .rule,
            .code("make **test**"),
            .paragraph("#nothashtag"),
        ])
    #expect(Markdown.blocks("```\nstill streaming") == [.code("still streaming")], "an unclosed block runs to the end")
}

@Test func boldAndCodeLoseTheirMarksAndLinksShowTheirAddressWithNothingToClick() {
    let bold = Markdown.inline("a **bold** and `code` word")
    #expect(String(bold.characters) == "a bold and code word")
    let link = Markdown.inline("see [the docs](https://example.com/x) now")
    #expect(String(link.characters) == "see the docs (https://example.com/x) now")
    #expect(link.runs[\.link].allSatisfy { $0.0 == nil }, "nothing to click: a link isn't opened (GUARDRAILS 18)")
    #expect(String(Markdown.inline("<https://example.com>").characters) == "https://example.com", "said once")
    #expect(String(Markdown.inline("**unclosed").characters) == "**unclosed", "a half-streamed mark stays as it is")
}

@Test func aTableBecomesRowsAndOtherBarsStayText() {
    let table = """
        Sizes:
        | Name | Size |
        | :--- | ---: |
        | a \\| b | `1` |
        | short |
        | x | 2 | extra |
        After
        """
    let rows = [["Name", "Size"], ["a | b", "`1`"], ["short", ""], ["x", "2"]]
    #expect(Markdown.blocks(table) == [.paragraph("Sizes:"), .table(rows), .paragraph("After")])
    #expect(Markdown.blocks("a | b\n--- | ---\n1 | 2") == [.table([["a", "b"], ["1", "2"]])], "no outer bars")
    #expect(Markdown.blocks("| a |\n| - |\n\nx | y") == [.table([["a"]]), .paragraph("x | y")], "ends at a blank line")
    #expect(Markdown.blocks("run a | b\nthen c") == [.paragraph("run a | b\nthen c")])
    #expect(Markdown.blocks("a | b\n---") == [.paragraph("a | b"), .rule])
    #expect(Markdown.blocks("| a | b |") == [.paragraph("| a | b |")], "still streaming")
}

@Test func headingsStandOutAndListsSitClose() {
    let (h, p, b) = (Markdown.Block.heading(level: 2, text: ""), Markdown.Block.paragraph(""), item)
    #expect(Markdown.gap(h, after: nil) == 0, "the reply starts at the top of its row")
    #expect(Markdown.gap(h, after: p) > 2 * Markdown.gap(p, after: h), "a heading belongs to what follows it")
    #expect(Markdown.gap(b, after: b) < Markdown.gap(p, after: p))
    #expect(Markdown.gap(b, after: b) > 1.5 * Look.reading / 3, "more than between an item's own lines")
    let sizes = (1...6).map(Markdown.size(level:))
    #expect(sizes == [20, 18, 16, 16, 16, 16] && sizes.allSatisfy { $0 > Look.reading })
}

private let item = Markdown.Block.bullet(indent: 0, text: "")

@Test func codeInALineIsSmallerAndTinted() {
    let runs = Markdown.styled("run `make` now", size: 15).runs
    #expect(runs.map { $0.swiftUI.backgroundColor != nil } == [false, true, false])
    #expect(runs.map { $0.swiftUI.font != nil } == [false, true, false])
}

@MainActor private func fitted(_ text: String, zoom: Double = 1) -> CGSize {
    let view = MarkdownText(text: text).environment(\.zoom, zoom)
    return NSHostingController(rootView: view).sizeThatFits(in: CGSize(width: 2000, height: 100_000))
}

@MainActor @Test func wordsStopAtAReadableWidthAndCodeFillsTheColumn() {
    let long = String(repeating: "word ", count: 200)
    #expect(fitted(long).width <= Look.line)
    #expect(fitted("- " + long).width <= Look.line + 30, "a list's words too")
    #expect(fitted(long, zoom: 1.5).width > Look.line, "zoomed text gets a longer line, so as many words fit")
    #expect(fitted("```\nx\n```").width == 2000)
    let line = fitted("one").height
    #expect(fitted("one\ntwo").height - line > 1.4 * Look.reading, "lines have room between them")
}

@MainActor @Test func aTableIsDrawnWithEveryRow() {
    let two = fitted("| a | b |\n|---|---|\n| 1 | 2 |")
    let three = fitted("| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |")
    #expect(two.width < 200, "as wide as its words need")
    #expect(three.height > two.height + 15)
}

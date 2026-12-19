import Foundation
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

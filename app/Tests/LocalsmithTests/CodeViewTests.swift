import AppKit
import SwiftUI
import Testing

@testable import Localsmith

/// The pieces of code in one colour, as text.
private func parts(_ code: String, _ path: String, _ part: CodeColours.Part) -> [String] {
    CodeColours.marks(code, path: path).filter { $0.part == part }.map { (code as NSString).substring(with: $0.range) }
}

@Test func codeOfEveryKindHasItsColours() {
    let py = "def a():  # if\n    return \"it's # not\" + '1' * 20"
    #expect(parts(py, "a.py", .word) == ["def", "return"])
    #expect(parts(py, "a.py", .comment) == ["# if"])
    #expect(parts(py, "a.py", .text) == ["\"it's # not\"", "'1'"])
    #expect(parts(py, "a.py", .number) == ["20"])
    let rust = "fn a<'x>(b: &'x str) { /* let */ let c = 'y'; } // fn"
    #expect(parts(rust, "a.rs", .word) == ["fn", "let"], "a lifetime isn't text")
    #expect(parts(rust, "a.rs", .text) == ["'y'"])
    #expect(parts(rust, "a.rs", .comment) == ["/* let */", "// fn"])
    #expect(parts("{\"a\": \"b\", \"c\": [1, true]}", "a.json", .name) == ["\"a\"", "\"c\""])
    #expect(parts("a:hover {\n  --bg: #f4f5f7;\n  margin: 0 1.5rem;\n}", "a.css", .name) == ["--bg", "margin"])
    #expect(parts("build: # x\n\techo hi", "Makefile", .comment) == ["# x"])
    #expect(CodeColours.marks("def if 1", path: "notes.txt").isEmpty, "plain text stays plain")
}

@Test func aPagesStylesAndScriptsHaveTheirOwnColours() {
    let page =
        "<p class=\"a\">if 1</p>\n<style>\nb { top: 1px; }\n</style>\n<script>\nif (x) { y = \"<p>\" }\n</script>\n<!-- c -->"
    #expect(parts(page, "a.html", .word) == ["if"], "only the script's, not the page's words")
    #expect(parts(page, "a.html", .name).contains("top") && parts(page, "a.html", .name).contains("<style"))
    #expect(parts(page, "a.html", .text) == ["\"a\"", "\"<p>\""])
    #expect(parts(page, "a.html", .comment) == ["<!-- c -->"])
}

@Test func aVeryLongFileStaysOneColour() {
    let code = String(repeating: "if 1\n", count: CodeColours.most / 5 + 1)
    #expect(CodeColours.marks(code, path: "a.py").isEmpty)
}

@MainActor private func opened(_ content: String, wrap: Bool = true) throws -> (CodeText, NSWindow) {
    let host = NSHostingView(rootView: CodeView(content: content, path: "a.py", wrap: wrap))
    let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 300, height: 400), styleMask: .borderless, backing: .buffered,
        defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    func find(_ v: NSView) -> CodeText? { v as? CodeText ?? v.subviews.lazy.compactMap(find).first }
    return (try #require(find(host)), window)
}

@MainActor @Test func everyLineHasItsNumberAndAWrappedOneOnlyOne() throws {
    let long = "    x = " + String(repeating: "word ", count: 20)
    let (text, window) = try opened("a\n\(long)\nb\n\nc\n")
    defer { window.close() }
    let numbers = text.numbers(in: text.bounds)
    #expect(numbers.map(\.number) == [1, 2, 3, 4, 5], "the last line's end isn't a sixth")
    #expect(numbers[2].y - numbers[1].y > 2.5 * (numbers[1].y - numbers[0].y), "line 2 takes several rows")
    #expect(text.string == "a\n\(long)\nb\n\nc\n", "copying gives the file's text, without numbers")
    #expect(!text.isEditable && text.isSelectable)
}

/// 23 Dec: the rest of a wrapped line went back to the edge, so its place in the code was lost.
@MainActor @Test func aWrappedLineGoesOnUnderItsOwnStart() throws {
    let (text, window) = try opened("    x = " + String(repeating: "word ", count: 20))
    defer { window.close() }
    let layout = try #require(text.layoutManager)
    let letter = ("0" as NSString).size(withAttributes: [.font: try #require(text.font)]).width
    let x = layout.lineFragmentUsedRect(forGlyphAt: layout.glyphIndexForCharacter(at: 80), effectiveRange: nil).minX
    #expect(abs(x - 6 * letter) < 1, "4 spaces and 2 letters in, not at \(x)")
}

@MainActor @Test func aLongWordStaysBesideItsIndent() throws {
    let (text, window) = try opened("a\n        " + String(repeating: "w", count: 60) + "\nb")
    defer { window.close() }
    let layout = try #require(text.layoutManager)
    func row(_ at: Int) -> CGFloat {
        layout.lineFragmentRect(forGlyphAt: layout.glyphIndexForCharacter(at: at), effectiveRange: nil).minY
    }
    #expect(row(2) == row(10), "its first letter is on the row with its number")
}

@MainActor @Test func withoutWrappingALineRunsOnToTheRight() throws {
    let (text, window) = try opened(String(repeating: "word ", count: 100), wrap: false)
    defer { window.close() }
    #expect(text.frame.width > 2000, "\(text.frame.width)")
    let (wrapped, other) = try opened(String(repeating: "word ", count: 100))
    defer { other.close() }
    #expect(wrapped.frame.width <= 300 && wrapped.frame.height > 150)
}

/// 23 Dec: beside the button, a file's name was cut to "...ml"; and the line under the bars broke at the tree.
@MainActor @Test func theFilesPanelsBarsShareOneLine() throws {
    let model = AppModel(link: nil)
    let project = ProjectInfo(project: 1, name: "a", path: "/tmp/a", missing: false, env: false, notes: .absent)
    var b = Browser()
    b.open("index.html")
    b.shown["index.html"] = .success("<p>")
    model.browsers[1] = b
    let line = try drawn(FilesPanel(model: model, chat: 1, project: project), NSSize(width: 501, height: 400))
    let across = (20..<120).filter { y in (0..<490).allSatisfy { line($0, y) } }
    #expect(across.count == 2, "under the tabs, and under the filter and the file's bar: \(across)")
}

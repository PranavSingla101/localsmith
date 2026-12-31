import SwiftUI

/// A reply's Markdown, drawn: headings, lists, quotes, rules, tables, code blocks, and bold, italic and
/// code within a line. SwiftUI draws Markdown only in text written into the code, and never
/// blocks, so replies showed `**` and `##` (19 Dec). Links and images are never loaded or opened:
/// each shows its text and full address (GUARDRAILS section 18).
enum Markdown {
    enum Block: Equatable {
        case heading(level: Int, text: String)
        case paragraph(String)
        case bullet(indent: Int, text: String)
        case numbered(indent: Int, number: String, text: String)
        case quote(String)
        case code(String)
        /// Its rows, the header first, each with as many cells as the header.
        case table([[String]])
        case rule
    }

    /// The blocks of a reply. An unclosed code block, as while a reply streams, runs to the end.
    static func blocks(_ text: String) -> [Block] {
        var out: [Block] = []
        var paragraph: [String] = []
        var code: [String]?
        var tableOpen = false
        func endParagraph() {
            if !paragraph.isEmpty { out.append(.paragraph(paragraph.joined(separator: "\n"))) }
            paragraph = []
        }
        for line in text.components(separatedBy: "\n") {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            if trimmed.hasPrefix("```") {
                if let c = code {
                    out.append(.code(c.joined(separator: "\n")))
                    code = nil
                } else {
                    endParagraph()
                    code = []
                }
                continue
            }
            if code != nil {
                code?.append(line)
                continue
            }
            if let header = paragraph.last, let table = table(header, trimmed) {
                paragraph.removeLast()
                endParagraph()
                out.append(table)
            } else if paragraph.isEmpty, tableOpen, trimmed.contains("|"), case .table(let rows) = out.last {
                let row = cells(trimmed) + Array(repeating: "", count: rows[0].count)
                out[out.count - 1] = .table(rows + [Array(row.prefix(rows[0].count))])
                continue
            } else if let block = block(line, trimmed) {
                endParagraph()
                out.append(block)
            } else if trimmed.isEmpty {
                endParagraph()
            } else {
                paragraph.append(line)
            }
            if case .table = out.last { tableOpen = !trimmed.isEmpty && paragraph.isEmpty } else { tableOpen = false }
        }
        endParagraph()
        if let c = code { out.append(.code(c.joined(separator: "\n"))) }
        return out
    }

    /// A table's first row, if `line` is the `| --- | --- |` that goes under `header`.
    private static func table(_ header: String, _ line: String) -> Block? {
        let (names, marks) = (cells(header), cells(line))
        let dashes = marks.allSatisfy { $0.contains("-") && $0.allSatisfy { "-:".contains($0) } }
        return header.contains("|") && line.contains("|") && dashes && names.count == marks.count
            ? .table([names]) : nil
    }

    /// A table line's cells. `\|` is a bar within a cell.
    private static func cells(_ line: String) -> [String] {
        var parts = line.trimmingCharacters(in: .whitespaces).replacingOccurrences(of: "\\|", with: "\u{0}")
            .components(separatedBy: "|")
        if parts.count > 1, parts[0].isEmpty { parts.removeFirst() }
        if parts.count > 1, parts[parts.count - 1].isEmpty { parts.removeLast() }
        return parts.map {
            $0.replacingOccurrences(of: "\u{0}", with: "|").trimmingCharacters(in: .whitespaces)
        }
    }

    /// The space above a block. More above a heading than under it, and list items closer, so a
    /// reply reads as sections (every gap was 8 points, and it read as one block, 22 Dec).
    static func gap(_ block: Block, after last: Block?) -> CGFloat {
        guard let last else { return 0 }
        switch (last, block) {
        case (.heading, .heading): return 12
        case (_, .heading): return 26
        case (.heading, _): return 8
        case (.bullet, .bullet), (.bullet, .numbered), (.numbered, .bullet), (.numbered, .numbered): return 10
        default: return 12
        }
    }

    /// A heading's size: each level but the smallest is bigger than the reply's text.
    static func size(level: Int) -> CGFloat { [20, 18, 16][min(level, 3) - 1] }

    /// A line as it's drawn: code a little smaller, as SF Mono looks bigger than SF Pro, on a tint.
    static func styled(_ text: String, size: CGFloat) -> AttributedString {
        var a = inline(text)
        for (intent, range) in a.runs[\.inlinePresentationIntent] {
            guard let intent, intent.contains(.code) else { continue }
            let weight: Font.Weight = intent.contains(.stronglyEmphasized) ? .semibold : .regular
            a[range].swiftUI.font = .system(size: size * 0.88, weight: weight, design: .monospaced)
            a[range].swiftUI.backgroundColor = Color(Look.card)
        }
        return a
    }

    /// A line that is a block of its own, or nil for paragraph text and blank lines.
    private static func block(_ line: String, _ trimmed: String) -> Block? {
        let indent = (line.prefix { $0 == " " }.count) / 2
        let hashes = trimmed.prefix { $0 == "#" }.count
        if (1...6).contains(hashes), trimmed.dropFirst(hashes).first == " " {
            return .heading(level: hashes, text: String(trimmed.dropFirst(hashes + 1)))
        }
        if ["---", "***", "___"].contains(trimmed) { return .rule }
        if let first = trimmed.first, "-*+".contains(first), trimmed.dropFirst().first == " " {
            return .bullet(indent: indent, text: String(trimmed.dropFirst(2)))
        }
        let digits = trimmed.prefix { $0.isNumber }
        let after = trimmed.dropFirst(digits.count)
        if !digits.isEmpty, digits.count < 4, let mark = after.first, ".)".contains(mark),
            after.dropFirst().first == " "
        {
            return .numbered(indent: indent, number: "\(digits).", text: String(after.dropFirst(2)))
        }
        if trimmed.hasPrefix(">") {
            return .quote(String(trimmed.dropFirst()).trimmingCharacters(in: .whitespaces))
        }
        return nil
    }

    /// Bold, italic, code and struck text within a line. A link or image becomes its text and
    /// full address, with nothing to click.
    static func inline(_ text: String) -> AttributedString {
        let options = AttributedString.MarkdownParsingOptions(interpretedSyntax: .inlineOnlyPreservingWhitespace)
        guard var a = try? AttributedString(markdown: text, options: options) else { return AttributedString(text) }
        for (url, range) in a.runs[\.link].reversed() {
            guard let url else { continue }
            a[range].link = nil
            let address = url.absoluteString
            if String(a[range].characters) != address {
                a.insert(AttributedString(" (\(address))"), at: range.upperBound)
            }
        }
        for (url, range) in a.runs[\.imageURL].reversed() {
            guard let url else { continue }
            a[range].imageURL = nil
            a.insert(AttributedString(" (image: \(url.absoluteString))"), at: range.upperBound)
        }
        return a
    }
}

/// A reply's text, drawn from its Markdown. Words stop at a width that's easy to read; code and
/// tables use the whole column.
struct MarkdownText: View {
    let text: String
    /// The size of its text, before zoom.
    var size = Look.reading
    @Environment(\.zoom) private var zoom

    var body: some View {
        let blocks = Markdown.blocks(text)
        VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { i, block in
                view(block).padding(.top, Markdown.gap(block, after: i > 0 ? blocks[i - 1] : nil))
            }
        }
        .textSelection(.enabled)
    }

    @ViewBuilder private func view(_ block: Markdown.Block) -> some View {
        switch block {
        case .heading(let level, let text):
            let size = Markdown.size(level: level) * size / Look.reading
            words(Text(Markdown.styled(text, size: size * zoom)).fontWeight(.semibold), size)
                .accessibilityAddTraits(.isHeader)
        case .paragraph(let text):
            line(text)
        case .bullet(let indent, let text):
            item("•", text, indent: indent)
        case .numbered(let indent, let number, let text):
            item(number, text, indent: indent)
        case .quote(let text):
            line(text).foregroundStyle(Color(Look.quiet)).padding(.leading, 12)
                .overlay(alignment: .leading) { Rectangle().fill(Color(Look.lines)).frame(width: 3) }
        case .code(let text):
            CodeBlock(text: text, size: size - 2)
        case .table(let rows):
            table(rows)
        case .rule:
            Rectangle().fill(Color(Look.lines)).frame(height: 1).padding(.vertical, 4)
        }
    }

    private func line(_ text: String) -> some View {
        words(Text(Markdown.styled(text, size: size * zoom)), size)
    }

    private func words(_ text: Text, _ size: CGFloat) -> some View {
        text.reading(size).fixedSize(horizontal: false, vertical: true)
            .frame(maxWidth: Look.line * zoom, alignment: .leading)
    }

    private func item(_ mark: String, _ text: String, indent: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(mark).reading(size).monospacedDigit().foregroundStyle(Color(Look.quiet))
                .frame(minWidth: mark == "•" ? nil : 24 * zoom, alignment: .trailing)
            line(text)
        }
        .padding(.leading, CGFloat(indent) * 20)
    }

    private func table(_ rows: [[String]]) -> some View {
        Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 24, verticalSpacing: 7) {
            ForEach(Array(rows.enumerated()), id: \.offset) { i, row in
                GridRow {
                    ForEach(Array(row.enumerated()), id: \.offset) { _, cell in
                        Text(Markdown.styled(cell, size: (size - 1) * zoom)).fontWeight(i == 0 ? .semibold : nil)
                            .reading(size - 1).fixedSize(horizontal: false, vertical: true)
                    }
                }
                if i < rows.count - 1 {
                    Rectangle().fill(Color(Look.lines)).frame(height: 1).gridCellUnsizedAxes(.horizontal)
                }
            }
        }
    }
}

/// A code block, with Copy while the pointer is over it.
private struct CodeBlock: View {
    let text: String
    let size: CGFloat
    @State private var hovering = false

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            Text(text).reading(size, design: .monospaced).fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            CopyButton(text: text, name: "Copy code", showing: hovering)
        }
        .padding(12).background(Color(Look.card), in: .rect(cornerRadius: 8)).onHover { hovering = $0 }
    }
}

extension View {
    /// Text to read at length: this size, zoomed, with about half its size again between lines
    /// (the Mac's own line spacing suits labels, and made replies look packed, 22 Dec).
    func reading(_ size: CGFloat = Look.reading, design: Font.Design = .default) -> some View {
        modifier(Reading(size: size, design: design))
    }
}

private struct Reading: ViewModifier {
    @Environment(\.zoom) private var zoom
    let size: CGFloat
    let design: Font.Design

    func body(content: Content) -> some View {
        content.zfont(size: size, design: design).lineSpacing(size * zoom / 3)
    }
}

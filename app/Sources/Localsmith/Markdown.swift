import SwiftUI

/// A reply's Markdown, drawn: headings, lists, quotes, rules, code blocks, and bold, italic and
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
        case rule
    }

    /// The blocks of a reply. An unclosed code block, as while a reply streams, runs to the end.
    static func blocks(_ text: String) -> [Block] {
        var out: [Block] = []
        var paragraph: [String] = []
        var code: [String]?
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
            if let block = block(line, trimmed) {
                endParagraph()
                out.append(block)
            } else if trimmed.isEmpty {
                endParagraph()
            } else {
                paragraph.append(line)
            }
        }
        endParagraph()
        if let c = code { out.append(.code(c.joined(separator: "\n"))) }
        return out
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

/// A reply's text, drawn from its Markdown.
struct MarkdownText: View {
    let text: String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(Markdown.blocks(text).enumerated()), id: \.offset) { _, block in
                view(block)
            }
        }
        .textSelection(.enabled)
    }

    @ViewBuilder private func view(_ block: Markdown.Block) -> some View {
        switch block {
        case .heading(let level, let text):
            line(text).zfont(level == 1 ? .title2 : level == 2 ? .title3 : .body, weight: .semibold)
                .padding(.top, 4)
        case .paragraph(let text):
            line(text)
        case .bullet(let indent, let text):
            item("•", text, indent: indent)
        case .numbered(let indent, let number, let text):
            item(number, text, indent: indent)
        case .quote(let text):
            line(text).foregroundStyle(Color(Look.quiet)).padding(.leading, 10)
                .overlay(alignment: .leading) { Rectangle().fill(Color(Look.lines)).frame(width: 3) }
        case .code(let text):
            Text(text).zfont(.callout, design: .monospaced).fixedSize(horizontal: false, vertical: true)
                .padding(10).frame(maxWidth: .infinity, alignment: .leading)
                .background(Color(Look.card), in: .rect(cornerRadius: 8))
        case .rule:
            Rectangle().fill(Color(Look.lines)).frame(height: 1).padding(.vertical, 4)
        }
    }

    private func line(_ text: String) -> some View {
        Text(Markdown.inline(text)).fixedSize(horizontal: false, vertical: true)
    }

    private func item(_ mark: String, _ text: String, indent: Int) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Text(mark).foregroundStyle(Color(Look.quiet))
            line(text)
        }
        .padding(.leading, CGFloat(indent) * 16)
    }
}

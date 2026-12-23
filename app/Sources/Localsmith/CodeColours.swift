import AppKit

/// Colours for code in the Files panel. It knows the shapes most languages share (comments, text,
/// numbers, common words), not their grammar: a wrong guess is only a wrong colour.
enum CodeColours {
    enum Part: String, CaseIterable {
        case comment, text, word, name, number

        var colour: NSColor {
            switch self {
            case .comment: Look.quiet
            case .text: Look.green
            case .word, .name: Look.blue
            case .number: Look.amber
            }
        }
    }

    struct Mark: Equatable {
        let range: NSRange
        let part: Part
    }

    /// Over this many letters a file stays one colour, so it still opens at once.
    static let most = 300_000

    static func marks(_ code: String, path: String) -> [Mark] {
        let all = NSRange(location: 0, length: (code as NSString).length)
        guard all.length <= most, let kind = kind(path) else { return [] }
        guard kind == .page else { return find(kind, in: code, all) }
        // A page's styles and scripts have their own colours; its tags are read around them.
        var (found, at): ([Mark], Int) = ([], 0)
        for m in inside.matches(in: code, range: all) {
            let style = m.range(withName: "style")
            let body = style.location == NSNotFound ? m.range(withName: "script") : style
            found += find(.page, in: code, NSRange(location: at, length: body.location - at))
            found += find(style.location == NSNotFound ? .slashes : .style, in: code, body)
            at = NSMaxRange(body)
        }
        return found + find(.page, in: code, NSRange(location: at, length: all.length - at))
    }

    // MARK: Kinds of file

    enum Kind: Hashable { case hash, slashes, style, page, data }

    static func kind(_ path: String) -> Kind? {
        let name = (path as NSString).lastPathComponent.lowercased()
        if ["makefile", "dockerfile", "gemfile"].contains(name) { return .hash }
        return switch (name as NSString).pathExtension {
        case "py", "rb", "sh", "bash", "zsh", "yml", "yaml", "toml", "r", "pl", "mk": .hash
        case "swift", "rs", "js", "mjs", "cjs", "ts", "jsx", "tsx", "c", "h", "cc", "cpp", "hpp", "m", "java", "kt",
            "go", "cs", "php", "dart", "scala":
            .slashes
        case "css", "scss", "less": .style
        case "html", "htm", "xml", "svg", "vue", "plist": .page
        case "json", "jsonc": .data
        default: nil
        }
    }

    private static let inside = regex(
        #"<style\b[^>]*>(?<style>[\s\S]*?)</style>|<script\b[^>]*>(?<script>[\s\S]*?)</script>"#)
    private static let quotes = #""(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'"#
    private static let number = #"(?<number>\b(?:0x[0-9a-fA-F_]+|\d[\d_]*(?:\.\d+)?)\b)"#

    private static let rules: [Kind: NSRegularExpression] = [
        .hash: regex(
            #"(?<text>"""[\s\S]*?"""|'''[\s\S]*?'''|"# + quotes + #")|(?<comment>(?<![\w$&])#[^\n]*)|"#
                + words(
                    "and as assert async await break case class continue def del do done elif else end esac except export "
                        + "false False fi finally for from function global if import in is lambda local module None nil "
                        + "nonlocal not or pass raise require return self then true True try unless until while with yield"
                )
                + "|" + number),
        .slashes: regex(
            #"(?<comment>//[^\n]*|/\*[\s\S]*?\*/)|(?<text>"""[\s\S]*?"""|`(?:\\.|[^`\\])*`|"(?:\\.|[^"\\\n])*""#
                // 'a' in Rust also names a lifetime, with no closing quote.
                + #"|'(?:\\.|[^'\\\n])*'(?!\w))|"#
                + words(
                    "as async await break case catch class const continue crate default defer do dyn else enum export extends "
                        + "extension extern false final fn for from func function guard if impl import in init interface "
                        + "internal is let loop match mod move mut new nil null override package private protocol pub "
                        + "public ref return self Self static struct super switch this throw throws trait true try type "
                        + "typeof undefined unsafe use var void where while yield")
                + "|" + number),
        .style: regex(
            #"(?<comment>/\*[\s\S]*?\*/)|(?<text>"# + quotes
                + #")|(?<name>(?<=[{;\s])[\w-]+(?=\s*:\s))|(?<word>@[\w-]+)|(?<number>#[0-9a-fA-F]{3,8}\b|(?<![\w-])-?(?:\d+\.?\d*|\.\d+)(?:%|[a-z]+)?)"#
        ),
        .page: regex(
            #"(?<comment><!--[\s\S]*?-->)|(?<name></?[A-Za-z][\w:-]*|<![A-Za-z]+|/?>)|(?<text>(?<==)(?:"[^"]*"|'[^']*'))"#
        ),
        .data: regex(
            #"(?<name>"(?:\\.|[^"\\\n])*"(?=\s*:))|(?<text>"(?:\\.|[^"\\\n])*")|(?<comment>//[^\n]*)|"#
                + words("true false null") + "|" + number),
    ]

    private static func words(_ list: String) -> String {
        #"(?<word>(?<![\w.$-])(?:"# + list.split(separator: " ").joined(separator: "|") + #")(?![\w-]))"#
    }

    private static func regex(_ pattern: String) -> NSRegularExpression {
        // The patterns are fixed, and a test reads a file of every kind.
        (try? NSRegularExpression(pattern: pattern)) ?? NSRegularExpression()
    }

    private static func find(_ kind: Kind, in code: String, _ range: NSRange) -> [Mark] {
        guard let rule = rules[kind], range.length > 0 else { return [] }
        let parts = Part.allCases.filter { rule.pattern.contains("(?<\($0.rawValue)>") }
        return rule.matches(in: code, options: .withTransparentBounds, range: range).compactMap { m in
            parts.first { m.range(withName: $0.rawValue).location != NSNotFound }.map { Mark(range: m.range, part: $0) }
        }
    }
}

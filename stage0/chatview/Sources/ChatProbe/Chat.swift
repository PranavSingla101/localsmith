// The chat: 1,000 made-up messages with prose, code, diffs and action lines, drawn as the design says.
import AppKit

extension NSColor {
    convenience init(hex: UInt32) {
        self.init(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255, blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}

enum Look {
    static let background = NSColor(hex: 0x1A1A1A), card = NSColor(hex: 0x2C2C2C), text = NSColor(hex: 0xECECEC)
    static let quiet = NSColor(hex: 0xABABAB), lines = NSColor(hex: 0x363636), green = NSColor(hex: 0x4CC38A), red = NSColor(hex: 0xFF8583)
    static let body = NSFont.systemFont(ofSize: 14), mono = NSFont.monospacedSystemFont(ofSize: 12.5, weight: .regular)
    static let column: CGFloat = 760
}

enum Kind: String { case you, agent, code, diff, action }

final class Message {
    let kind: Kind
    var text: String
    var heights: [CGFloat: CGFloat] = [:]       // by column width; only numbers are kept, never the drawn text
    init(_ kind: Kind, _ text: String) { self.kind = kind; self.text = text }

    static let foldAt = 40, foldShow = 8

    func drawn() -> NSAttributedString {
        let out = NSMutableAttributedString()
        let para = NSMutableParagraphStyle(); para.lineSpacing = 3
        func add(_ s: String, _ font: NSFont, _ colour: NSColor) {
            out.append(NSAttributedString(string: s, attributes: [.font: font, .foregroundColor: colour, .paragraphStyle: para]))
        }
        switch kind {
        case .you: add("You   ", Look.body, Look.quiet); add(text, Look.body, Look.text)
        case .agent: add(text, Look.body, Look.text)
        case .action: add("▸ " + text, Look.body, Look.quiet)
        case .code: add(text, Look.mono, Look.text)
        case .diff:
            let lines = text.split(separator: "\n", omittingEmptySubsequences: false)
            let shown = lines.count > Message.foldAt ? Array(lines.prefix(Message.foldShow)) : lines
            for (i, l) in shown.enumerated() {
                let colour = l.hasPrefix("+") ? Look.green : l.hasPrefix("-") ? Look.red : Look.quiet
                add(String(l) + (i < shown.count - 1 ? "\n" : ""), Look.mono, colour)
            }
            if lines.count > Message.foldAt { add("\n▸ \(lines.count - Message.foldShow) more lines", Look.body, Look.quiet) }
        }
        return out
    }
}

struct Seeded {
    var s: UInt64
    mutating func next() -> UInt64 { s ^= s << 13; s ^= s >> 7; s ^= s << 17; return s }
    mutating func int(_ n: Int) -> Int { Int(next() % UInt64(n)) }
    mutating func pick<T>(_ a: [T]) -> T { a[int(a.count)] }
}

enum Words {
    static let prose = ["the", "file", "reads", "a", "value", "and", "returns", "it", "after", "rounding", "so", "tests", "pass", "when",
                        "discount", "is", "applied", "first", "I", "checked", "cart.py", "function", "total", "list", "each", "item",
                        "should", "be", "counted", "once", "then", "the", "result", "goes", "back", "to", "caller", "without", "change"]
    static let names = ["total", "items", "price", "discount_pct", "rows", "path", "result", "count", "cache", "user"]
    static func sentence(_ r: inout Seeded) -> String {
        var w = (0..<(6 + r.int(14))).map { _ in r.pick(prose) }
        w[0] = w[0].prefix(1).uppercased() + w[0].dropFirst()
        return w.joined(separator: " ") + "."
    }
    static func codeLine(_ r: inout Seeded, indent: Int) -> String {
        let pad = String(repeating: "    ", count: indent)
        switch r.int(5) {
        case 0: return pad + "def \(r.pick(names))_\(r.int(90))(\(r.pick(names)), \(r.pick(names))):"
        case 1: return pad + "\(r.pick(names)) = round(\(r.pick(names)) * (1 - \(r.pick(names)) / 100), 2)"
        case 2: return pad + "for \(r.pick(names)) in \(r.pick(names)):"
        case 3: return pad + "if \(r.pick(names)) is None: return \(r.pick(names))"
        default: return pad + "return \(r.pick(names)) + \(r.int(1000))"
        }
    }
}

func makeChat(_ n: Int, seed: UInt64 = 7) -> [Message] {
    var r = Seeded(s: seed), out: [Message] = []
    while out.count < n {
        out.append(Message(.you, (0..<(1 + r.int(3))).map { _ in Words.sentence(&r) }.joined(separator: " ")))
        out.append(Message(.agent, Words.sentence(&r)))
        for _ in 0..<(1 + r.int(3)) {
            switch r.int(4) {
            case 0: out.append(Message(.action, "Read \(r.pick(Words.names)).py · lines 1–\(20 + r.int(200))"))
            case 1: out.append(Message(.action, "Ran make test · \(1 + r.int(30)) s · ✓ passed"))
            case 2:
                let lines = (0..<(5 + r.int(55))).map { _ in Words.codeLine(&r, indent: r.int(3)) }
                out.append(Message(.code, lines.joined(separator: "\n")))
            default:
                let count = r.int(4) == 0 ? 41 + r.int(80) : 3 + r.int(30)
                let lines = (0..<count).map { _ -> String in
                    let l = Words.codeLine(&r, indent: r.int(3)); return r.int(3) == 0 ? "- " + l : r.int(2) == 0 ? "+ " + l : "  " + l
                }
                out.append(Message(.diff, lines.joined(separator: "\n")))
            }
        }
        out.append(Message(.agent, (0..<(2 + r.int(5))).map { _ in Words.sentence(&r) }.joined(separator: " ")))
    }
    return Array(out.prefix(n))
}

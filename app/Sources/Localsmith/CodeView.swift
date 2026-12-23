import AppKit
import SwiftUI

/// A file's text with line numbers and colours. One text view, so you can select and copy across
/// lines (each line was its own before), and the numbers aren't copied.
struct CodeView: NSViewRepresentable {
    let content: String
    let path: String
    let wrap: Bool

    func makeNSView(context: Context) -> NSScrollView {
        let scroll = NSScrollView()
        scroll.drawsBackground = false
        scroll.hasVerticalScroller = true
        scroll.hasHorizontalScroller = true
        scroll.autohidesScrollers = true
        scroll.documentView = CodeText.make()
        return scroll
    }

    func updateNSView(_ scroll: NSScrollView, context: Context) {
        guard let text = scroll.documentView as? CodeText else { return }
        text.show(content, path: path, wrap: wrap, zoom: context.environment.zoom)
    }
}

final class CodeText: NSTextView, @preconcurrency NSLayoutManagerDelegate {
    /// Where each line starts, for its number.
    private(set) var starts: [Int] = []
    private var shown: (content: String, path: String, wrap: Bool, zoom: Double)?
    private var small = NSFont.monospacedSystemFont(ofSize: 11, weight: .regular)
    private(set) var gutter: CGFloat = 44

    /// The older text system: it gives the place of each line, which the numbers need.
    static func make() -> CodeText {
        let view = CodeText(usingTextLayoutManager: false)
        view.isEditable = false
        view.isSelectable = true
        view.drawsBackground = false
        view.isVerticallyResizable = true
        view.maxSize = NSSize(width: CGFloat.greatestFiniteMagnitude, height: .greatestFiniteMagnitude)
        view.layoutManager?.allowsNonContiguousLayout = true  // a long file is laid out as you scroll
        view.layoutManager?.delegate = view
        view.setAccessibilityLabel("File text")
        return view
    }

    func show(_ content: String, path: String, wrap: Bool, zoom: Double) {
        if let s = shown, s == (content, path, wrap, zoom) { return }
        let another = shown?.path != path
        shown = (content, path, wrap, zoom)
        starts = CodeText.starts(content)
        let font = NSFont.monospacedSystemFont(ofSize: 12 * zoom, weight: .regular)
        small = NSFont.monospacedSystemFont(ofSize: 11 * zoom, weight: .regular)
        let letter = ("0" as NSString).size(withAttributes: [.font: small]).width
        gutter = ceil(letter * CGFloat(max(3, String(starts.count).count)) + 28)
        textContainerInset = NSSize(width: (gutter + 10) / 2, height: 10)
        fit(wrap: wrap)
        textStorage?.setAttributedString(CodeText.styled(content, path: path, font: font))
        if !wrap, let textContainer {
            layoutManager?.ensureLayout(for: textContainer)  // its width is its longest line's
            sizeToFit()
        }
        if another { scroll(.zero) }
        needsDisplay = true
    }

    /// Wrapped, the text is as wide as the panel; not, as wide as its longest line.
    private func fit(wrap: Bool) {
        let room = enclosingScrollView?.contentSize.width ?? bounds.width
        isHorizontallyResizable = !wrap
        autoresizingMask = wrap ? [.width] : []
        textContainer?.widthTracksTextView = wrap
        if wrap {
            setFrameSize(NSSize(width: room, height: frame.height))
        } else {
            minSize = NSSize(width: room, height: 0)
            // Not the greatest number there is: the layout then gives up.
            textContainer?.size = NSSize(width: 1e7, height: 1e7)
        }
    }

    static func starts(_ content: String) -> [Int] {
        var (found, at): ([Int], Int) = ([0], 0)
        for unit in content.utf16 {
            at += 1
            if unit == 10 { found.append(at) }
        }
        // The end of the last line isn't another line.
        if found.count > 1, found.last == at { found.removeLast() }
        return found
    }

    /// The text in its colours. A line that wraps goes on under its own start, two letters in, not
    /// back at the edge.
    static func styled(_ content: String, path: String, font: NSFont) -> NSAttributedString {
        let letter = ("0" as NSString).size(withAttributes: [.font: font]).width
        func style(_ indent: Int) -> NSParagraphStyle {
            let s = NSMutableParagraphStyle()
            s.lineSpacing = font.pointSize / 4
            s.tabStops = []
            s.defaultTabInterval = letter * 4
            s.headIndent = letter * CGFloat(min(indent, 16) + 2)
            return s
        }
        let out = NSMutableAttributedString(
            string: content, attributes: [.font: font, .foregroundColor: Look.text, .paragraphStyle: style(0)])
        guard out.length <= CodeColours.most else { return out }
        out.beginEditing()
        let text = content as NSString
        var styles: [Int: NSParagraphStyle] = [:]
        for start in starts(content) {
            var (at, indent) = (start, 0)
            while at < text.length, let step = [32: 1, 9: 4][text.character(at: at)] {
                (at, indent) = (at + 1, indent + step)
            }
            guard indent > 0 else { continue }
            let s = styles[indent] ?? style(indent)
            styles[indent] = s
            out.addAttribute(
                .paragraphStyle, value: s, range: text.paragraphRange(for: NSRange(location: start, length: 0)))
        }
        for m in CodeColours.marks(content, path: path) {
            out.addAttribute(.foregroundColor, value: m.part.colour, range: m.range)
        }
        out.endEditing()
        return out
    }

    /// Whether a line may break before this letter: not between its indent and its first word, which
    /// left an empty row with the word under it.
    func layoutManager(_ layout: NSLayoutManager, shouldBreakLineByWordBeforeCharacterAt at: Int) -> Bool {
        guard let text = textStorage?.mutableString else { return true }
        var i = at - 1
        while i >= 0, [32, 9].contains(text.character(at: i)) { i -= 1 }
        return i >= 0 && text.character(at: i) != 10
    }

    // MARK: Line numbers

    override var textContainerOrigin: NSPoint { NSPoint(x: gutter, y: textContainerInset.height) }

    /// Behind the text: drawn with it, they'd be cut off at its edge.
    override func drawBackground(in rect: NSRect) {
        super.drawBackground(in: rect)
        for (number, y, height) in numbers(in: rect) {
            let label = NSAttributedString(
                string: String(number),
                attributes: [.font: small, .foregroundColor: Look.quiet.withAlphaComponent(0.7)])
            let size = label.size()
            label.draw(at: NSPoint(x: gutter - 14 - size.width, y: y + (height - size.height) / 2))
        }
    }

    /// The numbers to draw in a part of the view: each with the top and height of its first row.
    func numbers(in rect: NSRect) -> [(number: Int, y: CGFloat, height: CGFloat)] {
        guard let layout = layoutManager, let container = textContainer, let length = textStorage?.length else {
            return []
        }
        let origin = textContainerOrigin
        let part = NSRect(x: 0, y: rect.minY - origin.y, width: container.size.width, height: rect.height)
        let glyphs = layout.glyphRange(forBoundingRect: part, in: container)
        let letters = layout.characterRange(forGlyphRange: glyphs, actualGlyphRange: nil)
        var line = max((starts.firstIndex { $0 > letters.location } ?? starts.count) - 1, 0)
        var found: [(number: Int, y: CGFloat, height: CGFloat)] = []
        while line < starts.count, starts[line] <= NSMaxRange(letters) {
            let start = starts[line]
            let row =
                start < length
                ? layout.lineFragmentUsedRect(forGlyphAt: layout.glyphIndexForCharacter(at: start), effectiveRange: nil)
                : layout.extraLineFragmentRect
            let height = layout.defaultLineHeight(for: font ?? small)
            found.append((line + 1, row.minY + origin.y, height))
            line += 1
        }
        return found
    }
}

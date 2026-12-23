import AppKit
import SwiftUI

/// The colours of UI.md section 1, dark and light.
enum Look {
    static let background = pair(0x1A1A1A, 0xFFFFFF)
    static let sidebar = pair(0x212121, 0xF7F7F7)
    static let card = pair(0x2C2C2C, 0xF0F0F0)
    static let text = pair(0xECECEC, 0x0D0D0D)
    static let quiet = pair(0xABABAB, 0x5A5A5A)
    static let lines = pair(0x363636, 0xDEDEDE)
    static let hover = pair(0x353535, 0xE7E7E7)
    static let button = pair(0xF2F2F2, 0x0D0D0D)
    static let onButton = pair(0x0D0D0D, 0xF2F2F2)
    static let blue = pair(0x7AB7FF, 0x1B5FC4)
    static let amber = pair(0xF2B84B, 0x805300)
    static let red = pair(0xFF8583, 0xB42323)
    static let green = pair(0x4CC38A, 0x19714A)

    /// The chat column's width.
    static let column: CGFloat = 1080
    /// The size of a reply's text and yours, and the widest a line of a reply gets: about 105
    /// letters. At 13 points and the whole column a line was 120 or more, hard to follow (22 Dec).
    static let reading: CGFloat = 15
    static let line: CGFloat = 800

    static func pair(_ dark: UInt32, _ light: UInt32) -> NSColor {
        NSColor(name: nil) { a in
            let hex = a.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? dark : light
            return NSColor(
                srgbRed: CGFloat(hex >> 16 & 0xFF) / 255, green: CGFloat(hex >> 8 & 0xFF) / 255,
                blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
        }
    }
}

extension Color {
    init(_ c: NSColor) { self.init(nsColor: c) }
}

/// The sidebar mark for a chat's state (UI.md section 3): a symbol, with the word for VoiceOver.
struct Mark: View {
    let state: TaskState

    var body: some View {
        if let (symbol, colour, word) = Mark.look(state) {
            Image(systemName: symbol).zfont(size: 9, weight: .bold).foregroundStyle(Color(colour))
                .help(word).accessibilityLabel(word)
        }
    }

    static func look(_ s: TaskState) -> (String, NSColor, String)? {
        switch s {
        case .loading, .working: ("circle.fill", Look.blue, "Running")
        case .waiting: ("triangle.fill", Look.amber, "Needs you")
        case .queued: ("circle", Look.quiet, "Queued")
        case .failed, .interrupted: ("xmark", Look.red, "Failed")
        case .done, .stopped: nil
        }
    }
}

/// A line between parts of the window: one point, in the one line colour.
struct Rule: View {
    var upright = false

    var body: some View {
        Rectangle().fill(Color(Look.lines)).frame(width: upright ? 1 : nil, height: upright ? nil : 1)
    }
}

/// An upright line you drag to resize what's beside it. The room to grab it lies over its
/// neighbours: kept beside the line, it left gaps where the lines should meet (23 Dec).
struct Edge<G: Gesture>: View {
    let drag: G
    let reset: () -> Void

    var body: some View {
        Rule(upright: true).overlay {
            Color.clear.frame(width: 7).contentShape(.rect).gesture(drag).onTapGesture(count: 2, perform: reset)
                .onHover { $0 ? NSCursor.resizeLeftRight.push() : NSCursor.pop() }
                .accessibilityLabel("Resize")
        }
        .zIndex(1)
    }
}

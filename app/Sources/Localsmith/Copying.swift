import AppKit
import SwiftUI

/// Copy on a reply or a code block. It shows while the pointer is over what it copies, and a tick
/// for a moment after. It keeps its room, so nothing moves.
struct CopyButton: View {
    /// What's copied, exactly as the model wrote it: a reply as Markdown, a code block as code.
    let text: String
    let name: String
    let showing: Bool
    /// The text last copied, not just "yes": a row's view is used again for other rows.
    @State private var copied: String?

    var body: some View {
        let done = copied == text
        Button {
            CopyButton.copy(text)
            copied = text
        } label: {
            Image(systemName: done ? "checkmark" : "doc.on.doc").zfont(.callout)
                .foregroundStyle(Color(done ? Look.green : Look.quiet)).frame(width: 20, height: 16)
                .contentShape(.rect)
        }
        .buttonStyle(.plain).help(name).accessibilityLabel(done ? "Copied" : name)
        .opacity(showing || done ? 1 : 0)
        .task(id: copied) {
            guard copied != nil, (try? await Task.sleep(for: .seconds(1.5))) != nil else { return }
            copied = nil
        }
    }

    static func copy(_ text: String, to board: NSPasteboard = .general) {
        board.clearContents()
        board.setString(text, forType: .string)
    }
}

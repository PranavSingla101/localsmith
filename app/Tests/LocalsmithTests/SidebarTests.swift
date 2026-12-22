import AppKit
import SwiftUI
import Testing

@testable import Localsmith

private final class NoCore: Asking {
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {}
}

/// macOS paints a picked row blue while the sidebar has the keyboard; ours is grey (UI.md section 1).
@MainActor @Test func macOSDoesntPaintThePickedSidebarRow() throws {
    let host = NSHostingView(rootView: Sidebar(model: AppModel(link: NoCore())))
    let window = NSWindow(
        contentRect: .init(x: 0, y: 0, width: 240, height: 600), styleMask: [], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    func table(_ v: NSView) -> NSTableView? {
        v as? NSTableView ?? v.subviews.lazy.compactMap(table).first
    }
    #expect(try #require(table(host)).selectionHighlightStyle == .none)
}

import AppKit
import SwiftUI
import Testing

@testable import Localsmith

private final class NoCore: Asking {
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {}
}

@MainActor private func views<T: NSView>(_ v: NSView, _ type: T.Type) -> [T] {
    (v as? T).map { [$0] } ?? v.subviews.flatMap { views($0, type) }
}

/// The sidebar in a window, on New.
@MainActor private func sidebar() -> (AppModel, NSWindow, NSView) {
    let m = AppModel(link: NoCore())
    let host = NSHostingView(rootView: Sidebar(model: m))
    let window = NSWindow(
        contentRect: .init(x: 0, y: 0, width: 240, height: 600), styleMask: [], backing: .buffered, defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    return (m, window, host)
}

/// macOS paints a picked row blue while the sidebar has the keyboard; ours is grey (UI.md section 1).
@MainActor @Test func macOSDoesntPaintThePickedSidebarRow() throws {
    let (_, window, host) = sidebar()
    defer { window.close() }
    #expect(try #require(views(host, NSTableView.self).first).selectionHighlightStyle == .none)
}

/// The list itself says a row was picked only when the button comes up, so clicks felt late.
@MainActor @Test func aSidebarRowOpensAsTheMouseGoesDown() throws {
    let (m, window, host) = sidebar()
    defer { window.close() }
    let rows = views(host, RowWatch.Watcher.self).sorted {
        $0.convert($0.bounds, to: nil).midY > $1.convert($1.bounds, to: nil).midY
    }
    try #require(rows.count >= 2, "New and Mission Control")
    func down(_ row: NSView, _ keys: NSEvent.ModifierFlags = []) -> NSEvent {
        let r = row.convert(row.bounds, to: nil)
        return NSEvent.mouseEvent(
            with: .leftMouseDown, location: .init(x: r.midX, y: r.midY), modifierFlags: keys, timestamp: 0,
            windowNumber: window.windowNumber, context: nil, eventNumber: 1, clickCount: 1, pressure: 1)!
    }
    #expect(rows[1].isPressed(by: down(rows[1])))
    #expect(!rows[1].isPressed(by: down(rows[0])), "a click on another row")
    #expect(!rows[1].isPressed(by: down(rows[1], .control)), "that's a right-click")
    let over = NSView(frame: host.bounds)
    host.addSubview(over)
    #expect(!rows[1].isPressed(by: down(rows[1])), "something is over the row, as the RAM card can be")
    #expect(m.screen == .new)
    rows[1].press()
    #expect(m.screen == .mission && !m.wantsBox, "and the keyboard stays in the sidebar")
}

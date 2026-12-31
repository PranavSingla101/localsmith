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

private final class OneChat: Asking {
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        guard case .chatList = ask else { return done(.success(.done)) }
        let c = ChatSummary(chat: 1, title: "a", model: "m", effort: nil, state: .working, updated: 1)
        done(.success(.chats([c])))
    }
}

/// 31 Dec: a chat waiting for your approval was marked blue, as if it was running.
@MainActor @Test func aChatWaitingForYouIsMarkedAmberUntilYouAnswer() throws {
    let core = OneChat()  // the model holds it weakly
    let m = AppModel(link: core)
    m.coreStarted()
    m.refresh()
    /// Whether the sidebar has a dot of this colour, as drawn in dark mode.
    func drawn(_ colour: NSColor) throws -> Bool {
        let host = NSHostingView(rootView: Sidebar(model: m))
        let window = NSWindow(
            contentRect: .init(x: 0, y: 0, width: 240, height: 600), styleMask: [], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.appearance = NSAppearance(named: .darkAqua)
        window.contentView = host
        defer { window.close() }
        host.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        let map = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: map)
        var want: NSColor?
        window.appearance?.performAsCurrentDrawingAppearance { want = colour.usingColorSpace(map.colorSpace) }
        let w = try #require(want)
        // The right-hand edge of the rows, where only a chat's mark is. A dot is over 9 pixels wide.
        return stride(from: 0, to: map.pixelsHigh, by: 3).contains { y in
            stride(from: map.pixelsWide * 3 / 4, to: map.pixelsWide, by: 3).contains { x in
                guard let c = map.colorAt(x: x, y: y), c.alphaComponent > 0.9 else { return false }
                return abs(c.redComponent - w.redComponent) + abs(c.greenComponent - w.greenComponent)
                    + abs(c.blueComponent - w.blueComponent) < 0.06
            }
        }
    }
    try #require(m.chats.count == 1)
    #expect(try drawn(Look.blue) && !drawn(Look.amber), "working")
    let shows = Shows(what: "Edit a.py", detail: nil, risk: nil, always: false)
    let ask = AskEvent(chat: 1, message: 1, approval: "k", kind: "edit", fingerprint: "f", shows: shows)
    m.apply(.ask(ask))
    #expect(try drawn(Look.amber) && !drawn(Look.blue), "needs you")
    let other = ChatSummary(chat: 2, title: "b", model: "m", effort: nil, state: .working, updated: 1)
    #expect(m.mark(other) == .working, "only the chat that asks")
    m.answer(.deny, in: 1)
    #expect(m.mark(m.chats[0]) == .working, "you answered, so it goes on")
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

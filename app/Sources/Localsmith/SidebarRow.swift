import AppKit
import SwiftUI

extension View {
    /// A sidebar row that opens `screen`: grey while it's the one shown (UI.md section 1).
    func picks(_ screen: AppModel.Screen, _ model: AppModel) -> some View {
        let picked = model.screen == screen
        // The picked row's text would turn white with the keyboard here, unreadable in light mode.
        return foregroundStyle(picked ? AnyShapeStyle(Color(Look.text)) : AnyShapeStyle(.primary))
            .tag(screen).listRowBackground(
                RowBack(picked: picked) { if model.screen != screen { model.open(screen, fromSidebar: true) } })
    }
}

/// What's behind a sidebar row: grey when picked, fainter under the pointer.
struct RowBack: View {
    var picked = false
    /// The mouse went down on the row.
    var press: () -> Void = {}
    @State private var hovering = false

    var body: some View {
        RoundedRectangle(cornerRadius: 8).fill(Color(Look.hover).opacity(picked ? 1 : hovering ? 0.5 : 0))
            .padding(.horizontal, 10)
            .background(RowWatch(press: press, hover: { hovering = $0 }))
    }
}

/// Reaches the list's own table. It stops macOS painting the picked row, which it does in blue
/// while the sidebar has the keyboard, and opens a row as the mouse goes down: the list itself
/// says so only when the button comes up, so every click felt late (23 Dec).
struct RowWatch: NSViewRepresentable {
    let press: () -> Void
    let hover: (Bool) -> Void

    final class Watcher: NSView {
        var press: () -> Void = {}
        var hover: (Bool) -> Void = { _ in }
        private weak var table: NSTableView?
        private var monitor: Any?

        override func viewDidMoveToWindow() {
            find()
            if let monitor { NSEvent.removeMonitor(monitor) }
            monitor = nil
            guard window != nil else { return }
            monitor = NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] event in
                if self?.isPressed(by: event) == true { self?.press() }
                return event  // the list still gets it, for the keyboard, dragging and menus
            }
        }

        func find() {
            var v = superview
            while let up = v, !(up is NSTableView) { v = up.superview }
            table = v as? NSTableView
            table?.selectionHighlightStyle = .none
        }

        /// Whether a plain click landed on this row, and not on something over it, as the RAM card.
        func isPressed(by event: NSEvent) -> Bool {
            guard let window, event.window === window, !event.modifierFlags.contains(.control), let table,
                bounds.contains(convert(event.locationInWindow, from: nil)), let content = window.contentView,
                let hit = content.hitTest(content.superview?.convert(event.locationInWindow, from: nil) ?? .zero)
            else { return false }
            return hit === table || hit.isDescendant(of: table)
        }

        override func updateTrackingAreas() {
            super.updateTrackingAreas()
            trackingAreas.forEach(removeTrackingArea)
            addTrackingArea(
                NSTrackingArea(
                    rect: .zero, options: [.mouseEnteredAndExited, .activeInKeyWindow, .inVisibleRect], owner: self))
        }

        override func mouseEntered(with event: NSEvent) { hover(true) }
        override func mouseExited(with event: NSEvent) { hover(false) }
    }

    func makeNSView(context: Context) -> Watcher { Watcher() }

    func updateNSView(_ view: Watcher, context: Context) {
        (view.press, view.hover) = (press, hover)
        view.find()
    }
}

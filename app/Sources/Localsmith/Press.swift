import AppKit
import SwiftUI

/// A row in the Files panel's tree: acts as the mouse goes down, and is lit under the pointer. With
/// a tap for one click and a tap for two, each click waited to see if another came: up to half a
/// second (23 Dec).
struct Press: ViewModifier {
    let picked: Bool
    /// How many quick clicks this one makes: 2 on a double-click's second.
    let act: (Int) -> Void
    @State private var hovering = false

    func body(content: Content) -> some View {
        content.contentShape(.rect)
            .background(
                Color(Look.hover).opacity(picked ? 1 : hovering ? 0.5 : 0), in: .rect(cornerRadius: 6)
            )
            .overlay(PressWatch(act: act))
            .onHover { hovering = $0 }
            .accessibilityAddTraits(.isButton).accessibilityAction { act(1) }
    }

    /// Only a mouse event has a count; asking another for one stops the app.
    static func clicks(_ event: NSEvent) -> Int {
        [.leftMouseDown, .leftMouseUp, .leftMouseDragged].contains(event.type) ? event.clickCount : 1
    }
}

/// Takes the left button only. The menu, the tip and scrolling go to what's under it.
struct PressWatch: NSViewRepresentable {
    let act: (Int) -> Void

    func makeNSView(context: Context) -> Pressed { Pressed() }
    func updateNSView(_ view: Pressed, context: Context) { view.act = act }

    final class Pressed: NSView {
        var act: (Int) -> Void = { _ in }

        override func hitTest(_ point: NSPoint) -> NSView? {
            guard let e = NSApp?.currentEvent, takes(e) else { return nil }
            return super.hitTest(point)
        }

        /// Control and a click is a right-click.
        func takes(_ e: NSEvent) -> Bool { e.type == .leftMouseDown && !e.modifierFlags.contains(.control) }

        override func mouseDown(with event: NSEvent) { act(event.clickCount) }
    }
}

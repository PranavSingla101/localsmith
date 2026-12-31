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

/// How much taller than the window its content is once `change` shows something in a chat.
@MainActor private func overflow(_ change: (AppModel) -> Void) -> CGFloat {
    let m = AppModel(link: NoCore())
    m.open(.chat(1))
    let c = NSHostingController(rootView: MainView(model: m))
    let w = NSWindow(contentViewController: c)
    w.isReleasedWhenClosed = false
    defer { w.close() }
    w.setContentSize(.init(width: 900, height: 652))
    RunLoop.main.run(until: Date().addingTimeInterval(0.3))
    change(m)
    RunLoop.main.run(until: Date().addingTimeInterval(0.6))
    let tallest = views(c.view, NSSplitView.self).map { $0.frame.height }.max() ?? 0
    return tallest - c.view.frame.height
}

/// SwiftUI measures the chat at almost no width, where a notice wraps to thousands of points. The
/// sidebar and message box then lay outside the window (found by hand, 24 Dec).
@MainActor @Test(arguments: [ModelFit.tooLong, "too_big", "over_gpu"])
func aModelNoticeNeverMakesTheContentTallerThanTheWindow(_ fit: String) {
    let why = "This chat is about 12k tokens, and this model takes 8k"
    #expect(overflow { $0.notFitting = ("small", ModelFit(fit: fit, why: why)) } == 0)
}

@MainActor @Test(arguments: [false, true])
func theMemoryWarningNeverMakesTheContentTallerThanTheWindow(panel: Bool) {
    let fit = ModelFit(fit: "too_big", why: "needs about 16.2 GB, 7.6 GB can be freed")
    var shown = false
    let over = overflow {
        $0.models = [info("q4", "Qwen 4 35B")]
        $0.settings = ["default_model": "q4"]
        if panel { $0.toggleTasks(in: 1) }
        $0.newModel = "q4"
        $0.screen = panel ? .chat(1) : .new
        $0.room = Room(model: "q4", fit: fit, instead: "ink")
        shown = $0.roomNote != nil
    }
    #expect(shown && over == 0)
}

@MainActor @Test(arguments: [false, true])
func aLongApprovalNeverMakesTheContentTallerThanTheWindow(panel: Bool) {
    let command = "Run " + String(repeating: "python3 -m unittest shop.tests ", count: 8)
    let shows = Shows(what: command, detail: nil, risk: "deletes files", always: false)
    let event = AskEvent(chat: 1, message: 2, approval: "k7Q2", kind: "command", fingerprint: "b41c", shows: shows)
    #expect(
        overflow {
            if panel { $0.toggleTasks(in: 1) }
            $0.apply(.ask(event))
        } == 0)
}

/// Only the ring's thin line took clicks, so one in its middle did nothing (found by hand, 24 Dec).
@MainActor @Test func aClickInTheMiddleOfTheRingOpensItsDetails() throws {
    let parts = ContextParts(app: 100, notes: 0, messages: 400, files: 0, output: 0)
    let facts = RingFacts(ContextEvent(chat: 1, used: 500, limit: 8192, estimated: false, parts: parts))
    let host = NSHostingView(rootView: ContextRing(facts: facts).frame(width: 60, height: 60))
    let w = NSWindow(
        contentRect: .init(x: 0, y: 0, width: 60, height: 60), styleMask: [.titled], backing: .buffered, defer: false)
    w.isReleasedWhenClosed = false
    w.contentView = host
    w.orderFront(nil)
    defer { w.close() }
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    func popovers() -> Int { NSApp.windows.filter { $0.isVisible && $0.className.contains("Popover") }.count }
    let before = popovers()
    for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
        w.sendEvent(
            NSEvent.mouseEvent(
                with: type, location: .init(x: 30, y: 30), modifierFlags: [],
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: w.windowNumber, context: nil,
                eventNumber: 1, clickCount: 1, pressure: 1)!)
    }
    RunLoop.main.run(until: Date().addingTimeInterval(0.5))
    #expect(popovers() == before + 1)
}

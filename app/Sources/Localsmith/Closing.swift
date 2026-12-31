import AppKit

/// Closing the window and quitting (REQUIREMENTS D19 and D20). Closing leaves the app running, so
/// a task goes on; quitting asks first if that would stop one. Until 31 Dec closing quit, and
/// stopped whatever was running without a word.
extension AppModel {
    /// The main window closed. Tasks go on, and you're told of approvals and failures.
    func windowClosed() {
        closed = true
        windowShown(false)
    }

    /// The main window is back. What it shows is read again, and only now counts as seen.
    func windowOpened() {
        windowShown(true)
        if closed { open(screen) }
    }

    /// What to ask before quitting, or nil if nothing would be stopped.
    var quitWarning: (title: String, text: String)? {
        let live = chats.filter { [.queued, .loading, .working, .waiting].contains($0.state) }
        guard coreRunning, !live.isEmpty || !testing.isEmpty else { return nil }
        let keep = "To let it go on, close the window instead."
        if live.isEmpty { return ("Tests are still running", "Quitting stops them. \(keep)") }
        let stops = "you can continue \(live.count == 1 ? "it" : "them") when you're back. \(keep)"
        return live.count == 1
            ? ("A task is still running", "Quitting stops “\(live[0].title)”; \(stops)")
            : ("\(live.count) tasks are still running", "Quitting stops them; \(stops)")
    }
}

extension AppDelegate: NSWindowDelegate {
    func windowWillClose(_ notification: Notification) {
        model.windowClosed()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    /// The Dock icon was clicked, or the app opened again: the window comes back, even with
    /// Settings open. macOS brings back a minimised one itself.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        guard let window, !window.isVisible, !window.isMiniaturized else { return true }
        showMain()
        return false
    }

    /// Brings the main window back, closed or minimised.
    func showMain() {
        NSApp.activate()
        if window?.isMiniaturized == true { window?.deminiaturize(nil) }
        window?.makeKeyAndOrderFront(nil)
        model.windowOpened()
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        guard let warning = model.quitWarning else { return .terminateNow }
        let ask = NSAlert()
        (ask.messageText, ask.informativeText) = (warning.title, warning.text)
        ask.addButton(withTitle: "Cancel")  // first, so Return doesn't stop a task
        ask.addButton(withTitle: "Quit").hasDestructiveAction = true
        NSApp.activate()
        return ask.runModal() == .alertSecondButtonReturn ? .terminateNow : .terminateCancel
    }
}

import AppKit

/// Closing the window leaves the app running, so a task goes on (REQUIREMENTS D19). Until 31 Dec
/// it quit, and stopped whatever was running without a word.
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
}

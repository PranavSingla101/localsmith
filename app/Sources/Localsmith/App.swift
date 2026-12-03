import AppKit

/// Names the app and the core share. The core is found next to the app's own program.
enum AppInfo {
    static let name = "Localsmith"
    static let coreName = "localsmith-core"

    static func coreURL(appExecutable: URL) -> URL {
        appExecutable.deletingLastPathComponent().appendingPathComponent(coreName)
    }
}

/// Stage 1.1: an empty window. The chat arrives in Stage 1.6.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 900, height: 600),
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        window.title = AppInfo.name
        window.center()
        window.makeKeyAndOrderFront(nil)
        self.window = window
        NSApp.activate()
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

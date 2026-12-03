import AppKit

/// Names the app and the core share. The core is found next to the app's own program.
enum AppInfo {
    static let name = "Localsmith"
    static let coreName = "localsmith-core"

    static func coreURL(appExecutable: URL) -> URL {
        appExecutable.deletingLastPathComponent().appendingPathComponent(coreName)
    }

    /// What to say if the app and core can't work together, or nil if they can.
    static func mismatch(app: String?, core: String?) -> String? {
        guard let core else { return "The core is missing or won't start. Rebuild the app." }
        guard let app else { return nil }  // a development run, outside an app bundle
        return app == core ? nil : "App and core don't match (app \(app), core \(core)). Rebuild the app."
    }
}

/// Stage 1.3: a window that starts the core and says how it is. The chat arrives in Stage 1.6.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private var window: NSWindow?
    private var link: CoreLink?
    private let note = NSTextField(labelWithString: "Starting…")

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 900, height: 600),
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        window.title = AppInfo.name
        note.frame = NSRect(x: 24, y: 24, width: 852, height: 24)
        note.autoresizingMask = [.width, .maxYMargin]
        window.contentView?.addSubview(note)
        window.center()
        window.makeKeyAndOrderFront(nil)
        self.window = window
        NSApp.activate()
        startCore()
    }

    func applicationWillTerminate(_ notification: Notification) {
        link?.stop()
    }

    private func startCore() {
        guard let exe = Bundle.main.executableURL else { return }
        let core = AppInfo.coreURL(appExecutable: exe)
        let mine = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String
        let theirs = CoreLink.version(of: core)
        if let problem = AppInfo.mismatch(app: mine, core: theirs) {
            note.stringValue = problem
            return
        }
        let link = CoreLink(
            core: core,
            onEvent: { [weak self] event in
                MainActor.assumeIsolated {
                    if case .error(let e) = event { self?.note.stringValue = e.text }
                }
            },
            onStatus: { [weak self] status in
                MainActor.assumeIsolated { self?.show(status) }
            })
        self.link = link
        link.start()
    }

    private func show(_ status: CoreLink.Status) {
        switch status {
        case .starting: note.stringValue = "Starting the core…"
        case .stopped: note.stringValue = "The core stopped."
        case .failed(let why): note.stringValue = why
        case .running:
            link?.ask(.chatList) { [weak self] result in
                MainActor.assumeIsolated {
                    guard case .success(.chats(let chats)) = result else { return }
                    self?.note.stringValue = "Core running · \(chats.count) chats"
                }
            }
        }
    }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

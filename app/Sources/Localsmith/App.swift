import AppKit
import SwiftUI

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

/// Starts the core and shows the main window. Keys: ⌘N for New (UI.md section 16).
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    var window: NSWindow?
    private var link: CoreLink?
    let model = AppModel(link: nil)
    private var alerts: Alerts?

    /// The main window, kept once closed so it can come back (Closing.swift).
    func makeWindow() -> NSWindow {
        let window = NSWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1100, height: 720),
            styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView],
            backing: .buffered,
            defer: false
        )
        window.title = AppInfo.name
        window.contentMinSize = NSSize(width: 900, height: 600)
        window.contentViewController = NSHostingController(rootView: MainView(model: model))
        window.isReleasedWhenClosed = false
        window.delegate = self
        self.window = window
        return window
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        let window = makeWindow()
        model.showSettings = { [weak self] in self?.openSettings() }
        window.setFrameAutosaveName("Main")
        window.center()
        window.makeKeyAndOrderFront(nil)
        NotificationCenter.default.addObserver(
            forName: NSWindow.didChangeOcclusionStateNotification, object: window, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self, let w = self.window else { return }
                self.model.windowShown(w.occlusionState.contains(.visible))
            }
        }
        NSApp.mainMenu = menu()
        model.announce = { text in
            NSAccessibility.post(
                element: NSApp as Any, notification: .announcementRequested,
                userInfo: [.announcement: text, .priority: NSAccessibilityPriorityLevel.high.rawValue])
        }
        startAlerts()
        NSApp.appearance = Theme(rawValue: UserDefaults.standard.string(forKey: "theme") ?? "")?.appearance
        NSApp.activate()
        model.open(.mission)  // the opening page (F19); asked once the core runs
        startCore()
    }

    /// Notifications and the Dock badge (F21). Notifications need an app bundle: without one,
    /// in a development run, asking for the center stops the program.
    private func startAlerts() {
        model.badge = { n in NSApp.dockTile.badgeLabel = n > 0 ? "\(n)" : nil }
        guard Bundle.main.bundleIdentifier != nil else { return }
        let alerts = Alerts { [weak self] chat in
            self?.model.alertClicked(chat)
            self?.showMain()
        }
        // With its window closed you'd miss an approval, even with Localsmith in front.
        model.inFront = { [weak self] in NSApp.isActive && self?.window?.isVisible == true }
        model.alertsOn = { UserDefaults.standard.object(forKey: "notifications") as? Bool ?? true }
        model.notify = { alerts.post($0) }
        model.withdraw = { alerts.withdraw($0) }
        self.alerts = alerts
    }

    func applicationDidBecomeActive(_ notification: Notification) {
        model.cameToFront()
    }

    func applicationWillTerminate(_ notification: Notification) {
        link?.stop()
    }

    @objc func newChat() {
        model.open(.new)
        showMain()
    }

    @objc func openMission() {
        model.open(.mission)
        showMain()
    }

    @objc func openNumbered(_ sender: NSMenuItem) {
        model.openChat(number: sender.tag)
        showMain()
    }

    @objc func pickModel() {
        showMain()
        model.pickingModel = true
    }

    @objc func stopEverything() {
        model.stopEverything()
    }

    @objc func zoom(_ sender: NSMenuItem) {
        model.zoom(by: sender.tag)
    }

    @objc func toggleSidebar() {
        model.sidebarShown.toggle()
    }

    private var settingsWindow: NSWindow?

    @objc func openSettings() {
        if settingsWindow == nil {
            let w = NSWindow(contentViewController: NSHostingController(rootView: SettingsView(model: model)))
            w.title = "Settings"
            w.styleMask = [.titled, .closable]
            w.isReleasedWhenClosed = false
            w.center()
            settingsWindow = w
        }
        settingsWindow?.makeKeyAndOrderFront(nil)
    }

    private func menu() -> NSMenu {
        let bar = NSMenu()
        let app = NSMenu()
        app.addItem(withTitle: "Settings…", action: #selector(openSettings), keyEquivalent: ",").target = self
        app.addItem(.separator())
        app.addItem(
            withTitle: "Quit \(AppInfo.name)", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        let file = NSMenu(title: "File")
        file.addItem(withTitle: "New Chat", action: #selector(newChat), keyEquivalent: "n").target = self
        file.addItem(withTitle: "Close Window", action: #selector(NSWindow.performClose(_:)), keyEquivalent: "w")
        let chat = NSMenu(title: "Chat")
        for n in 1...9 {
            let item = chat.addItem(
                withTitle: "Chat \(n) in the Sidebar", action: #selector(openNumbered), keyEquivalent: "\(n)")
            item.target = self
            item.tag = n
        }
        chat.addItem(.separator())
        let model = chat.addItem(withTitle: "Choose Model…", action: #selector(pickModel), keyEquivalent: "m")
        model.keyEquivalentModifierMask = [.command, .option]
        model.target = self
        chat.addItem(withTitle: "Stop Everything", action: #selector(stopEverything), keyEquivalent: ".").target = self
        let view = NSMenu(title: "View")
        let mission = view.addItem(withTitle: "Mission Control", action: #selector(openMission), keyEquivalent: "m")
        (mission.keyEquivalentModifierMask, mission.target) = ([.command, .shift], self)
        view.addItem(.separator())
        for (title, key, by) in [("Zoom In", "=", 1), ("Zoom Out", "-", -1), ("Actual Size", "0", 0)] {
            let item = view.addItem(withTitle: title, action: #selector(zoom), keyEquivalent: key)
            (item.target, item.tag) = (self, by)
        }
        view.addItem(.separator())
        view.addItem(withTitle: "Show or Hide Sidebar", action: #selector(toggleSidebar), keyEquivalent: "\\").target =
            self
        let edit = NSMenu(title: "Edit")
        for (t, a, k) in [
            ("Undo", "undo:", "z"), ("Cut", "cut:", "x"), ("Copy", "copy:", "c"), ("Paste", "paste:", "v"),
            ("Select All", "selectAll:", "a"),
        ] {
            edit.addItem(withTitle: t, action: Selector(a), keyEquivalent: k)
        }
        for m in [app, file, edit, chat, view] {
            bar.addItem(withTitle: m.title, action: nil, keyEquivalent: "").submenu = m
        }
        return bar
    }

    private func startCore() {
        guard let exe = Bundle.main.executableURL else { return }
        let core = AppInfo.coreURL(appExecutable: exe)
        let mine = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String
        if let problem = AppInfo.mismatch(app: mine, core: CoreLink.version(of: core)) {
            model.status = problem
            model.apply(.error(ErrorEvent(code: "core", text: problem, chat: nil)))
            return
        }
        let link = CoreLink(
            core: core,
            onEvent: { [weak self] event in
                MainActor.assumeIsolated { self?.model.apply(event) }
            },
            onStatus: { [weak self] status in
                MainActor.assumeIsolated { self?.show(status) }
            })
        self.link = link
        model.attach(link)
        link.start()
    }

    private func show(_ status: CoreLink.Status) {
        switch status {
        case .starting: model.status = "Starting the core…"
        case .stopped:
            model.coreStopped()
            model.status = "The core stopped."
        case .failed(let why):
            model.coreStopped()
            model.apply(.error(ErrorEvent(code: "core", text: why, chat: nil)))
        case .running:
            model.status = "Running"
            model.coreStarted()
            model.refresh()
            model.loadModels()
            model.loadMission()  // so the Dock badge is right after the core restarts too
        }
    }
}

import SwiftUI

/// What only you turn on or take back for a project: commands reading `.env` (GUARDRAILS
/// section 8) and commands you always allow (section 11). The core keeps both.
extension AppModel {
    /// The switch "Commands may read .env files". The core refuses while a task there is unfinished.
    /// `done` runs only once the core has changed it.
    func setEnv(_ project: UInt64, on: Bool, done: @escaping @MainActor () -> Void = {}) {
        problem = nil  // why it was refused before no longer holds, or is said again
        ask(.projectEnv(project: project, on: on)) { [weak self] _ in
            self?.refresh()
            done()
        }
    }

    /// You know copies of `.env` values may remain in project files: new chats may browse again.
    func confirmEnvLeft(_ project: UInt64) {
        ask(.projectEnvConfirm(project: project)) { [weak self] _ in self?.refresh() }
    }

    /// Removes one "always allow" command, so it asks again.
    func forget(_ command: String, in project: UInt64) {
        ask(.projectForget(project: project, command: command)) { [weak self] _ in self?.refresh() }
    }
}

/// The sheet for the `.env` switch: before turning it on, or the warning after turning it off.
struct EnvAsk: Identifiable, Equatable {
    let project: UInt64
    let name: String
    /// It was turned off, and copies may remain.
    let left: Bool
    var id: String { "\(project) \(left)" }

    init(_ p: ProjectInfo, left: Bool) { (project, name, self.left) = (p.project, p.name, left) }

    var title: String { left ? "Copies may remain in \(name)" : "Let commands in \(name) read .env files?" }
    var points: [String] {
        left
            ? [
                "Commands can no longer read .env files here.",
                "A command may have copied a value from one into another file. Localsmith doesn't remove those copies.",
                "Once you confirm, new chats in this project may browse again, and could read such a file. "
                    + "Chats that were here while the switch was on never can.",
            ]
            : [
                "Commands the agent runs can read .env and .env.* files in this project. Keys and other secrets stay closed.",
                "Browsing is switched off for every chat in the project, and stays off for them if you turn this off later.",
                "Commands still have no network. Values from .env are hidden in their output, but short or encoded "
                    + "ones can be missed.",
            ]
    }
    var yes: String { left ? "Let New Chats Browse" : "Turn On" }
    var no: String { left ? "Not Now" : "Keep Off" }
}

/// Drawn by the app, over the window. The safe answer is the default, and the other wakes after
/// 0.8 s, as on an approval card (GUARDRAILS section 11).
struct EnvSheet: View {
    let model: AppModel
    let asking: EnvAsk
    let close: () -> Void
    @State private var awake = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Label(asking.title, systemImage: "key").zfont(.title3)
            ForEach(asking.points, id: \.self) { Text("• \($0)").fixedSize(horizontal: false, vertical: true) }
            HStack {
                Spacer()
                Button(asking.no, role: .cancel, action: close).keyboardShortcut(.defaultAction)
                Button(asking.yes) {
                    if asking.left {
                        model.confirmEnvLeft(asking.project)
                    } else {
                        model.setEnv(asking.project, on: true)
                    }
                    close()
                }
                .disabled(!awake)
            }
        }
        .padding(20).frame(width: 520)
        .onExitCommand(perform: close)
        .task {
            try? await Task.sleep(for: .seconds(Approval.delay))
            awake = true
        }
    }
}

/// Settings, Safety: the commands you always allow in a project, each with Remove.
struct SavedRules: View {
    let model: AppModel
    let project: ProjectInfo

    var body: some View {
        if project.rules.isEmpty {
            Text("None saved in \(project.name).").foregroundStyle(Color(Look.quiet))
        }
        ForEach(project.rules, id: \.command) { r in
            HStack(alignment: .firstTextBaseline) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Approval.codes(r.command, strict: false)).zfont(.body, design: .monospaced)
                        .textSelection(.enabled)
                    Text(SavedRules.used(r)).zfont(.caption).foregroundStyle(Color(Look.quiet))
                }
                Spacer()
                Button("Remove") { model.forget(r.command, in: project.project) }
                    .accessibilityLabel("Remove \(r.command)")
            }
        }
    }

    /// When it was last used, and when it goes if it isn't used again.
    static func used(_ r: SavedRule, now: Date = .now) -> String {
        let days = max(0, Int(now.timeIntervalSince1970 - TimeInterval(r.used)) / 86_400)
        let ago = days == 0 ? "Used today" : days == 1 ? "Used yesterday" : "Used \(days) days ago"
        let left = max(0, 30 - days)
        return "\(ago) · expires in \(left) \(left == 1 ? "day" : "days") if unused"
    }
}

import AppKit
import SwiftUI

/// The Mac's folder window: only you choose a project folder; the model can't (GUARDRAILS section 7).
@MainActor
func chooseFolder() -> String? {
    let panel = NSOpenPanel()
    (panel.canChooseDirectories, panel.canChooseFiles, panel.allowsMultipleSelection) = (true, false, false)
    panel.prompt = "Choose"
    panel.message = "Choose one project's folder"
    return panel.runModal() == .OK ? panel.url?.path : nil
}

/// A project in the sidebar: its name, a key if commands may read `.env`, and Missing.
struct ProjectLabel: View {
    let project: ProjectInfo

    var body: some View {
        HStack(spacing: 6) {
            Image(systemName: "folder").foregroundStyle(Color(Look.quiet))
            Text(project.name).lineLimit(1)
            if project.env {
                Text("🔑").help("Commands may read .env files").accessibilityLabel("Commands may read .env files")
            }
            Spacer()
            if project.missing {
                Text("Missing").font(.caption).foregroundStyle(Color(Look.amber))
                    .help("The folder was moved, renamed or replaced. Choose it again from this menu.")
            } else if project.notes == .changed {
                Image(systemName: "exclamationmark.triangle").foregroundStyle(Color(Look.amber))
                    .help("Its notes changed and are off until you review them")
                    .accessibilityLabel("Notes changed")
            }
        }
        .help(project.path)
    }
}

/// The project menu on New (UI.md section 4): your projects, No project, Add a folder.
struct ProjectMenu: View {
    @Bindable var model: AppModel

    var body: some View {
        Menu {
            Button("No Project") { model.newProject = nil }
            Divider()
            ForEach(model.projects.filter { !$0.missing }, id: \.project) { p in
                Button(p.name) { model.newProject = p.project }
            }
            Divider()
            Button("Add a Folder…") { if let path = chooseFolder() { model.lookAt(path) } }
        } label: {
            Text("Project: \(model.project(model.newProject)?.name ?? "No project")")
                .foregroundStyle(Color(Look.quiet))
        }
        .menuStyle(.button).buttonStyle(.plain).fixedSize()
    }
}

/// The mode menu (UI.md section 7): Manual, Plan, Accept edits, each with one line.
struct ModeMenu: View {
    @Bindable var model: AppModel

    static let modes: [(ChatMode, String)] = [
        (.manual, "Asks before every change and command"),
        (.plan, "Only reads, then hands you a plan to approve"),
        (.acceptEdits, "Makes edits without asking; commands and deletes still ask"),
    ]

    static func word(_ m: ChatMode) -> String {
        switch m {
        case .manual: "Manual"
        case .plan: "Plan"
        case .acceptEdits: "Accept edits"
        }
    }

    var body: some View {
        if let mode = model.shownMode() {
            Menu {
                ForEach(ModeMenu.modes, id: \.0) { m, line in
                    Button {
                        model.choose(mode: m)
                    } label: {
                        Text((m == mode ? "✓ " : "") + ModeMenu.word(m))
                        Text(line)
                    }
                }
            } label: {
                Text("Mode: \(ModeMenu.word(mode))").foregroundStyle(Color(Look.quiet))
            }
            .menuStyle(.button).buttonStyle(.plain).fixedSize()
            .accessibilityLabel("Mode: \(ModeMenu.word(mode))")
        }
    }
}

/// What the folder holds, before it's added; or a project's notes, before they're used.
/// Notes are off unless you turn them on here (F7 step 3).
struct AddingSheet: View {
    @Bindable var model: AppModel
    let adding: Adding
    @State private var useNotes = false

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(adding.project == nil ? "Add \(adding.name)?" : "Project notes for \(adding.name)").font(.title3)
            Text(adding.path).font(.caption).foregroundStyle(Color(Look.quiet)).textSelection(.enabled)
            if let w = adding.look.warning {
                Label(w, systemImage: "exclamationmark.triangle").foregroundStyle(Color(Look.amber))
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 10) {
                    notes
                    if adding.project == nil { found }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 360)
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { model.adding = nil }.keyboardShortcut(.cancelAction)
                if let project = adding.project {
                    Button("Use These Notes") { model.setNotes(project, use: true) }.disabled(!adding.notesUsable)
                } else {
                    Button("Add Project") { model.confirmAdd(useNotes: useNotes) }.keyboardShortcut(.defaultAction)
                }
            }
        }
        .padding(20).frame(width: 560)
    }

    @ViewBuilder private var notes: some View {
        if let n = adding.look.notes {
            Text("Notes in \(n.file), about \(n.tokens) tokens").font(.headline)
            Text("The model reads these at the start of every task. They can't change modes, rules, limits or tools.")
                .font(.caption).foregroundStyle(Color(Look.quiet))
            Text(n.text).font(.system(.body, design: .monospaced)).textSelection(.enabled)
                .padding(8).frame(maxWidth: .infinity, alignment: .leading).background(Color(Look.card))
            if !adding.notesUsable {
                Text("Over 2,000 tokens, so they can't be used. Shorten them first.").foregroundStyle(Color(Look.red))
            } else if adding.project == nil {
                Toggle("Use these notes", isOn: $useNotes)
            }
        } else {
            Text("No project notes (AGENTS.md or CLAUDE.md).").foregroundStyle(Color(Look.quiet))
        }
    }

    @ViewBuilder private var found: some View {
        let l = adding.look
        list("Control files: editing one always asks", l.control)
        list("Secret files: commands can't read them, and the model only if you allow", l.secrets)
        list("Links leading out of the folder", l.linksOut)
        Text(
            l.stopped
                ? "Looked at the first \(l.looked) files and folders, then stopped."
                : "Looked at \(l.looked) files and folders."
        )
        .font(.caption).foregroundStyle(Color(Look.quiet))
    }

    @ViewBuilder private func list(_ title: String, _ names: [String]) -> some View {
        if !names.isEmpty {
            Text(title).font(.headline)
            Text(names.joined(separator: "\n") + (names.count == 20 ? "\nand more" : ""))
                .font(.system(.caption, design: .monospaced)).textSelection(.enabled)
        }
    }
}

import AppKit
import SwiftUI

/// Settings (`⌘,`, UI.md section 14): General, Models, Safety (secret names so far) and Data.
struct SettingsView: View {
    @Bindable var model: AppModel

    var body: some View {
        TabView(selection: $model.settingsTab) {
            General().tabItem { Label("General", systemImage: "gearshape") }.tag(SettingsTab.general)
            Models(model: model).tabItem { Label("Models", systemImage: "cpu") }.tag(SettingsTab.models)
            Safety(model: model).tabItem { Label("Safety", systemImage: "lock.shield") }.tag(SettingsTab.safety)
            DataTab(model: model).tabItem { Label("Data", systemImage: "externaldrive") }.tag(SettingsTab.data)
        }
        .frame(width: 560, height: 420)
        .onAppear { model.loadModels() }
    }
}

enum SettingsTab: Hashable { case general, models, safety, data }

/// The app's own look: Mac, dark or light (REQUIREMENTS D23).
enum Theme: String, CaseIterable {
    case mac, dark, light

    var appearance: NSAppearance? {
        switch self {
        case .mac: nil
        case .dark: NSAppearance(named: .darkAqua)
        case .light: NSAppearance(named: .aqua)
        }
    }
}

private struct General: View {
    @AppStorage("theme") private var theme = Theme.mac.rawValue
    @AppStorage("notifications") private var notifications = true

    var body: some View {
        Form {
            Picker("Theme", selection: $theme) {
                Text("Same as the Mac").tag(Theme.mac.rawValue)
                Text("Dark").tag(Theme.dark.rawValue)
                Text("Light").tag(Theme.light.rawValue)
            }
            .onChange(of: theme, initial: true) { _, t in NSApp.appearance = Theme(rawValue: t)?.appearance }
            Toggle("Notifications for approvals and failed tasks", isOn: $notifications)
            Text(
                "Only while Localsmith isn't in front. They name the project, never code. macOS has its own switch too."
            )
            .foregroundStyle(Color(Look.quiet)).zfont(.callout)
            Text("Editor and sleep come with the stages that use them.")
                .foregroundStyle(Color(Look.quiet)).zfont(.callout)
        }
        .formStyle(.grouped)
    }
}

private struct Models: View {
    @Bindable var model: AppModel
    @State private var busy = ""

    var body: some View {
        let chosen = model.settings["default_model"] ?? ""
        Form {
            Picker("Default model", selection: binding("default_model")) {
                ForEach(model.models, id: \.model) { Text($0.name).tag($0.model) }
                if !model.models.contains(where: { $0.model == chosen }) { Text(chosen).tag(chosen) }
            }
            let has = model.efforts(chosen)
            if !has.isEmpty {
                Picker("Default effort", selection: binding("default_effort")) {
                    ForEach(has, id: \.self) { Text(ModelMenu.word($0)).tag($0.rawValue) }
                }
            }
            LabeledContent("llama.cpp") {
                HStack {
                    Text(model.engineText)
                        .lineLimit(1).truncationMode(.middle).foregroundStyle(Color(Look.quiet))
                    if model.canUseBuiltIn { Button("Use Built In") { model.useBuiltIn() } }
                    Button("Choose…") { chooseEngine() }
                }
            }
            Section("Busy files") {
                Text("While any of these exists, no model is loaded. One per line; ~ is your home folder.")
                    .zfont(.callout).foregroundStyle(Color(Look.quiet))
                TextEditor(text: $busy).zfont(.body, design: .monospaced).frame(height: 70)
                    .accessibilityLabel("Busy files")
                Button("Save busy files") { model.set("busy_files", busy) }
                    .disabled(busy == (model.settings["busy_files"] ?? ""))
            }
        }
        .formStyle(.grouped)
        .onChange(of: model.settings["busy_files"], initial: true) { _, v in busy = v ?? "" }
    }

    private func binding(_ key: String) -> Binding<String> {
        Binding(get: { model.settings[key] ?? "" }, set: { model.set(key, $0) })
    }

    /// llama.cpp's `llama-server`; the core checks it and fingerprints its folder.
    private func chooseEngine() {
        let panel = NSOpenPanel()
        panel.message = "Choose llama.cpp's llama-server program"
        panel.canChooseDirectories = false
        panel.treatsFilePackagesAsDirectories = true
        if panel.runModal() == .OK, let url = panel.url { model.set("engine_program", url.path) }
    }
}

/// Per project: secret names, files the model may never read or change (GUARDRAILS section 8),
/// and commands you always allow (section 11). Tool folders are for every project.
private struct Safety: View {
    @Bindable var model: AppModel
    @State private var chosen: UInt64?
    @State private var name = ""

    var body: some View {
        Form {
            if model.projects.isEmpty {
                Text("Add a project first.").foregroundStyle(Color(Look.quiet))
            } else {
                Picker("Project", selection: $chosen) {
                    ForEach(model.projects, id: \.project) { Text($0.name).tag(Optional($0.project)) }
                }
            }
            Section("Secret names") {
                Text(
                    "Files with these names stay closed to the model, like .env. A * matches any part of a name, as in *.vault."
                )
                .zfont(.callout).foregroundStyle(Color(Look.quiet))
                if let p = chosen.flatMap(model.project) { names(p) }
                if let why = model.secretsProblem {
                    Text(why).foregroundStyle(Color(Look.red)).textSelection(.enabled)
                }
            }
            if !model.projects.isEmpty {
                Section("Always allowed commands") {
                    Text(
                        "These run without asking. A changed control file, such as a Makefile, clears a project's list."
                    )
                    .zfont(.callout).foregroundStyle(Color(Look.quiet))
                    if let p = chosen.flatMap(model.project) { SavedRules(model: model, project: p) }
                }
            }
            ToolFolders(model: model)
        }
        .formStyle(.grouped)
        .onAppear {
            (model.secretsProblem, model.toolsProblem) = (nil, nil)
            model.refresh()  // a rule may have been saved or used since
        }
        .onChange(of: model.projects.map(\.project), initial: true) { _, ids in
            if chosen.map(ids.contains) != true { chosen = ids.first }
        }
    }

    @ViewBuilder private func names(_ p: ProjectInfo) -> some View {
        if p.secrets.isEmpty { Text("None added.").foregroundStyle(Color(Look.quiet)) }
        ForEach(p.secrets, id: \.self) { s in
            HStack {
                Text(s).zfont(.body, design: .monospaced)
                Spacer()
                Button("Remove") { model.removeSecret(s, from: p.project) }
                    .accessibilityLabel("Remove \(s)")
            }
        }
        HStack {
            TextField("Name", text: $name, prompt: Text("prod.json")).onSubmit(add)
                .accessibilityLabel("New secret name")
            Button("Add", action: add).disabled(name.trimmingCharacters(in: .whitespaces).isEmpty)
        }
    }

    private func add() {
        guard let p = chosen else { return }
        model.addSecret(name, to: p) { name = "" }
    }
}

private struct DataTab: View {
    @Bindable var model: AppModel
    @State private var asking = false
    @State private var clearing = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Storage(facts: model.dataFacts)
            HStack {
                Text("Activity").zfont(.headline)
                Spacer()
                Button("Export Log…") { exportLog() }
                Button("Clear Log…") { clearing = true }
            }
            List {
                ForEach(Array(model.log.enumerated()), id: \.offset) { _, e in
                    HStack(alignment: .top) {
                        Text(
                            Date(timeIntervalSince1970: TimeInterval(e.time)),
                            format: .dateTime.day().month().hour().minute()
                        )
                        .foregroundStyle(Color(Look.quiet)).monospacedDigit()
                        Text(e.text).textSelection(.enabled)
                    }
                }
                if model.logMore { Button("Show older") { model.loadLog(more: true) } }
            }
            HStack {
                Text("Chats are exported from the sidebar: right-click one.").zfont(.callout)
                    .foregroundStyle(Color(Look.quiet))
                Spacer()
                Button("Delete everything…", role: .destructive) { asking = true }
            }
        }
        .padding(16)
        .onAppear {
            model.loadLog()
            model.loadData()
        }
        .confirmationDialog("Clear the activity log?", isPresented: $clearing) {
            Button("Clear Log", role: .destructive) { model.clearLog() }
        } message: {
            Text("Every line is deleted, and one line is kept saying it was cleared.")
        }
        .confirmationDialog("Delete everything?", isPresented: $asking) {
            Button("Delete everything", role: .destructive) { model.deleteEverything() }
        } message: {
            Text(
                "Every chat, setting and log line is deleted, and can't be brought back. Your models and projects stay. "
                    + "Time Machine copies and macOS snapshots of them can't be reached from here."
            )
        }
    }

    private func exportLog() {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "Localsmith activity.txt"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        model.wholeLog { text in
            do {
                try text.write(to: url, atomically: true, encoding: .utf8)
            } catch {
                model.problem = "Couldn't save the log: \(error.localizedDescription)"
            }
        }
    }
}

/// Space used by each part of the data folder, and a line when FileVault is off (GUARDRAILS 18).
private struct Storage: View {
    let facts: DataFacts?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text("Storage").zfont(.headline)
            if let facts {
                ForEach(facts.storage, id: \.part) { s in
                    HStack {
                        Text(s.part)
                        Spacer()
                        Text(size(s.bytes)).monospacedDigit().foregroundStyle(Color(Look.quiet))
                    }
                }
                HStack {
                    Text("Total").bold()
                    Spacer()
                    Text(size(facts.storage.reduce(0) { $0 + $1.bytes })).monospacedDigit().bold()
                }
                if let line = fileVaultLine(facts.filevault) {
                    Text(line).zfont(.callout).foregroundStyle(Color(Look.amber))
                }
            } else {
                Text("Reading…").foregroundStyle(Color(Look.quiet))
            }
        }
    }

    private func size(_ bytes: UInt64) -> String {
        ByteCountFormatter.string(fromByteCount: Int64(clamping: bytes), countStyle: .file)
    }
}

/// What to say about FileVault: nothing when it's on.
func fileVaultLine(_ on: Bool?) -> String? {
    switch on {
    case true: nil
    case false:
        "FileVault is off, so your chats are kept unencrypted on this Mac. "
            + "You can turn it on in System Settings, Privacy & Security."
    case nil: "Couldn't tell whether FileVault is on."
    }
}

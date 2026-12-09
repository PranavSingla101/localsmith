import AppKit
import SwiftUI

/// Settings (`⌘,`, UI.md section 14): General, Models and Data in Stage 1.
struct SettingsView: View {
    @Bindable var model: AppModel

    var body: some View {
        TabView(selection: $model.settingsTab) {
            General().tabItem { Label("General", systemImage: "gearshape") }.tag(SettingsTab.general)
            Models(model: model).tabItem { Label("Models", systemImage: "cpu") }.tag(SettingsTab.models)
            DataTab(model: model).tabItem { Label("Data", systemImage: "externaldrive") }.tag(SettingsTab.data)
        }
        .frame(width: 560, height: 420)
        .onAppear { model.loadModels() }
    }
}

enum SettingsTab: Hashable { case general, models, data }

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

    var body: some View {
        Form {
            Picker("Theme", selection: $theme) {
                Text("Same as the Mac").tag(Theme.mac.rawValue)
                Text("Dark").tag(Theme.dark.rawValue)
                Text("Light").tag(Theme.light.rawValue)
            }
            .onChange(of: theme, initial: true) { _, t in NSApp.appearance = Theme(rawValue: t)?.appearance }
            Text("Editor, notifications and sleep come with the stages that use them.")
                .foregroundStyle(Color(Look.quiet)).font(.callout)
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
                    Text(model.settings["engine_program"].flatMap { $0.isEmpty ? nil : $0 } ?? "Not chosen")
                        .lineLimit(1).truncationMode(.middle).foregroundStyle(Color(Look.quiet))
                    Button("Choose…") { chooseEngine() }
                }
            }
            Section("Busy files") {
                Text("While any of these exists, no model is loaded. One per line; ~ is your home folder.")
                    .font(.callout).foregroundStyle(Color(Look.quiet))
                TextEditor(text: $busy).font(.system(.body, design: .monospaced)).frame(height: 70)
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

private struct DataTab: View {
    @Bindable var model: AppModel
    @State private var asking = false

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Activity").font(.headline)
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
                Text("Chats are exported from the sidebar: right-click one.").font(.callout)
                    .foregroundStyle(Color(Look.quiet))
                Spacer()
                Button("Delete everything…", role: .destructive) { asking = true }
            }
        }
        .padding(16)
        .onAppear { model.loadLog() }
        .confirmationDialog("Delete everything?", isPresented: $asking) {
            Button("Delete everything", role: .destructive) { model.deleteEverything() }
        } message: {
            Text(
                "Every chat, setting and log line is deleted, and can't be brought back. Your models and projects stay."
            )
        }
    }
}

import SwiftUI

/// The row under the message box with the model menu (UI.md section 8): each model numbered, with
/// what it is; Effort, hidden when the model has none.
struct ModelMenu: View {
    @Bindable var model: AppModel

    var body: some View {
        let current = model.current.model
        let effort = model.shownEffort()
        HStack {
            Spacer()
            Menu {
                ForEach(Array(model.models.enumerated()), id: \.element.model) { i, m in
                    Button {
                        model.choose(model: m.model)
                    } label: {
                        Text(title(m, current: current))
                        Text(detail(m))
                    }
                    .keyboardShortcut(
                        i < 9 ? KeyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: []) : nil)
                }
                if model.busyElsewhere {
                    Text("Loads when you send")
                }
                let has = model.efforts(current)
                if !has.isEmpty {
                    Divider()
                    Picker("Effort", selection: effortBinding(effort)) {
                        ForEach(has, id: \.self) { Text(ModelMenu.word($0)).tag($0) }
                    }
                    .pickerStyle(.menu)
                }
            } label: {
                Text(label(current, effort)).foregroundStyle(Color(Look.quiet))
            }
            .menuStyle(.button).buttonStyle(.plain).fixedSize()
            .popover(isPresented: $model.pickingModel, arrowEdge: .top) { Picking(model: model) }
            .help("Model and effort (⌥⌘M)").accessibilityLabel("Model: \(label(current, effort))")
            if case .chat(let id) = model.screen, let c = model.context[id] {
                ContextRing(facts: RingFacts(c), summarise: { model.summarise(id) })
            }
        }
        .font(.callout)
        .onAppear { if model.models.isEmpty { model.loadModels() } }
    }

    private func label(_ m: String, _ e: Effort?) -> String {
        let name = m.isEmpty ? "Choose a model" : model.name(m)
        return e.map { "\(name) \(ModelMenu.word($0))" } ?? name
    }

    private func title(_ m: ModelInfo, current: String) -> String {
        var parts: [String] = []
        if m.model == model.settings["default_model"] { parts.append("Default") }
        if m.loaded { parts.append("Loaded") }
        let mark = m.model == current ? "✓ " : ""
        return mark + m.name + (parts.isEmpty ? "" : " · " + parts.joined(separator: " · "))
    }

    private func detail(_ m: ModelInfo) -> String {
        let gb = Double(m.size) / 1_000_000_000
        return String(
            format: "%@ · file %.1f GB · %dk context", m.engine == .llama ? "llama.cpp" : "Ollama", gb,
            Int(m.context / 1024)
        )
    }

    private func effortBinding(_ e: Effort?) -> Binding<Effort> {
        Binding(get: { e ?? .low }, set: { model.choose(effort: $0) })
    }

    static func word(_ e: Effort) -> String {
        switch e {
        case .low: "Low"
        case .medium: "Medium"
        case .high: "High"
        case .off: "Thinking off"
        case .on: "Thinking on"
        }
    }
}

/// `⌥⌘M`: the same choices as a list you can use by keyboard: a number, or arrows and Return.
private struct Picking: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(Array(model.models.prefix(9).enumerated()), id: \.element.model) { i, m in
                Button {
                    model.choose(model: m.model)
                    model.pickingModel = false
                } label: {
                    HStack {
                        Text((m.model == model.current.model ? "✓ " : "") + m.name)
                        Spacer()
                        Text("\(i + 1)").foregroundStyle(Color(Look.quiet))
                    }
                    .contentShape(.rect)
                }
                .buttonStyle(.plain).padding(.vertical, 4)
                .keyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: [])
            }
            if model.models.isEmpty { Text("No models found on this Mac") }
        }
        .padding(12).frame(width: 280)
    }
}

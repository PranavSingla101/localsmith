import SwiftUI

/// The row under the message box with the model menu (UI.md section 8): Ready models, checked
/// on test tasks and numbered, best first; More models in a submenu; the build in use, when the
/// model has more than one; Effort, hidden when the model has none.
struct ModelMenu: View {
    @Bindable var model: AppModel

    var body: some View {
        HStack {
            Spacer()
            ViewThatFits(in: .horizontal) {  // beside an open panel there's room only for the name
                menu(words: true)
                menu(words: false)
            }
            .popover(isPresented: $model.pickingModel, arrowEdge: .top) { Picking(model: model) }
            if case .chat(let id) = model.screen, let c = model.context[id] {
                ContextRing(facts: RingFacts(c), summarise: { model.summarise(id) })
            }
        }
        .zfont(.callout)
        .onAppear { if model.models.isEmpty { model.loadModels() } }
    }

    private func menu(words: Bool) -> some View {
        let current = model.current.model
        let effort = model.shownEffort()
        let (ready, more) = model.groups()
        let state = model.loadState()
        return Menu {
            if !ready.isEmpty { Section("Ready") { rows(ready, current: current, numbered: true) } }
            if !more.isEmpty {
                Menu("More models") { rows(more, current: current, numbered: false) }
            }
            if let g = (ready + more).first(where: { g in g.builds.contains { $0.model == current } }),
                g.builds.count > 1
            {
                Menu("Build of \(g.name)") {
                    ForEach(g.builds, id: \.model) { b in
                        Button {
                            model.choose(model: b.model)
                        } label: {
                            Text((b.model == current ? "✓ " : "") + (b.build.isEmpty ? b.model : b.build))
                            Text(ModelMenu.detail(b))
                        }
                    }
                }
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
            HStack(spacing: 5) {
                if let mark = state.mark {
                    Image(systemName: mark.symbol).zfont(size: 8, weight: .bold).foregroundStyle(Color(mark.colour))
                }
                Text([label(current, effort), words ? state.words : nil].compactMap { $0 }.joined(separator: " · "))
            }
            .foregroundStyle(Color(Look.quiet))
        }
        .menuStyle(.button).buttonStyle(.plain).fixedSize()
        .help(["Model and effort (⌥⌘M)", state.words].compactMap { $0 }.joined(separator: ": "))
        .accessibilityLabel(
            ["Model: \(label(current, effort))", state.words].compactMap { $0 }.joined(separator: ", "))
    }

    /// The warning's words: the numbers, and what Load Anyway costs.
    static func notFittingText(_ f: ModelFit) -> String {
        switch f.fit {
        case ModelFit.tooLong:
            "\(f.why ?? ""). When you next send, the model in use now summarises the older messages first, then "
                + "this one loads. You still see every message."
        case "too_big":
            "It \(f.why ?? "needs more memory than macOS can free now"). Loading it anyway may slow the Mac "
                + "while macOS squeezes your other apps; it's loaded for this chat's next reply only."
        case "red": "Memory pressure is red. Close some apps, then pick it again."
        default: "It \(f.why ?? "needs more memory than this Mac has")."
        }
    }

    private func label(_ m: String, _ e: Effort?) -> String {
        let name = m.isEmpty ? "Choose a model" : model.name(m)
        return e.map { "\(name) \(ModelMenu.word($0))" } ?? name
    }

    @ViewBuilder
    private func rows(_ groups: [ModelGroup], current: String, numbered: Bool) -> some View {
        ForEach(Array(groups.enumerated()), id: \.element.name) { i, g in
            let m = g.pick(current: current)
            Button {
                model.choose(model: m.model)
            } label: {
                Text(title(g, m, current: current))
                Text(ModelMenu.detail(m))
            }
            .keyboardShortcut(
                numbered && i < 9 ? KeyboardShortcut(KeyEquivalent(Character("\(i + 1)")), modifiers: []) : nil)
        }
    }

    private func title(_ g: ModelGroup, _ m: ModelInfo, current: String) -> String {
        var parts: [String] = []
        if m.recommended { parts.append("Recommended") }
        if m.model == model.settings["default_model"] { parts.append("Default") }
        if m.loaded { parts.append("Loaded") }
        let mark = g.builds.contains { $0.model == current } ? "✓ " : ""
        return mark + g.name + (parts.isEmpty ? "" : " · " + parts.joined(separator: " · "))
    }

    /// What a build is: its test score, file size and context, or why it can't be used.
    static func detail(_ m: ModelInfo) -> String {
        let gb = String(format: "%.1f GB", Double(m.size) / 1_000_000_000)
        let size = "\(gb) · \(Int(m.context / 1024))k context"
        if !m.fits { return "Too big for this Mac's graphics chip · \(gb)" }
        guard let c = m.checked else { return "Not checked yet · \(size)" }
        let verdict = c.ready ? "" : " · not recommended"
        return "Passed \(c.passed) of \(c.of) test tasks\(verdict) · \(size)"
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
/// Ready models first, then More.
private struct Picking: View {
    @Bindable var model: AppModel

    var body: some View {
        let current = model.current.model
        let (ready, more) = model.groups()
        VStack(alignment: .leading, spacing: 2) {
            ForEach(Array((ready + more).prefix(9).enumerated()), id: \.element.name) { i, g in
                let m = g.pick(current: current)
                if i == ready.count {
                    Text("More models").foregroundStyle(Color(Look.quiet)).padding(.top, 6)
                }
                Button {
                    model.choose(model: m.model)
                    model.pickingModel = false
                } label: {
                    HStack {
                        Text((g.builds.contains { $0.model == current } ? "✓ " : "") + g.name)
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

/// The memory warning as you pick a model (GUARDRAILS section 15), under the box rather than a
/// pop-up, so nothing blocks the window. The chat keeps its model until you answer.
struct FitNote: View {
    @Bindable var model: AppModel

    var body: some View {
        if let n = model.notFitting {
            let tooBig = n.fit.fit == "too_big"
            let tooLong = n.fit.fit == ModelFit.tooLong
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Image(systemName: tooLong ? "text.badge.minus" : "memorychip").foregroundStyle(Color(Look.amber))
                VStack(alignment: .leading, spacing: 2) {
                    Text(
                        tooLong
                            ? "This chat is too long for \(model.name(n.model))"
                            : tooBig
                                ? "\(model.name(n.model)) may not fit in memory"
                                : "\(model.name(n.model)) can't load now"
                    )
                    .zfont(.callout, weight: .semibold)
                    Text(ModelMenu.notFittingText(n.fit)).zfont(.callout).foregroundStyle(Color(Look.quiet))
                        .fixedSize(horizontal: false, vertical: true)
                }
                Spacer()
                if tooBig {
                    Button("Load Anyway") { model.take(n.model, anyway: true) }
                }
                if tooLong {
                    Button("Summarise and Switch") { model.choose(model: n.model, shorten: true) }
                }
                Button(tooBig || tooLong ? "Cancel" : "OK") { model.notFitting = nil }.keyboardShortcut(.cancelAction)
            }
            .padding(10).background(RoundedRectangle(cornerRadius: 8).fill(Color(Look.card)))
            .transition(.opacity)
        }
    }
}

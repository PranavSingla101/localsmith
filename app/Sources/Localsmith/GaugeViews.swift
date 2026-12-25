import SwiftUI

/// The RAM card at the foot of the sidebar (UI.md section 10). Click for the parts and Unload.
struct RamCard: View {
    @Bindable var model: AppModel
    @State private var open = false

    var body: some View {
        if let m = model.memory {
            let r = RamFacts(m, total: ProcessInfo.processInfo.physicalMemory, chats: model.chats)
            let loaded = model.models.first { $0.loaded }
            Button {
                open.toggle()
            } label: {
                card(r, loaded?.name ?? "No model loaded")
            }
            .buttonStyle(.plain)
            .popover(isPresented: $open, arrowEdge: .top) { details(r, loaded: loaded) }
            .accessibilityLabel("Memory: \(r.summary), \(loaded?.name ?? "no model"), \(r.dotWord)")
        }
    }

    private func card(_ r: RamFacts, _ name: String) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                Circle().fill(Color(dot(r.dot))).frame(width: 7, height: 7).help(r.dotWord)
                Text(name).lineLimit(1)
            }
            GeometryReader { g in
                HStack(spacing: 0) {
                    Rectangle().fill(Color(bar(r.tone))).frame(width: g.size.width * r.shares.model)
                    Rectangle().fill(Color(bar(r.tone)).opacity(0.45)).frame(width: g.size.width * r.shares.other)
                    Spacer(minLength: 0)
                }
                .background(Color(Look.lines))
            }
            .frame(height: 4).clipShape(.capsule)
            Text(r.summary + (r.swapGrowing ? " · swap growing" : "")).zfont(.caption)
                .foregroundStyle(Color(Look.quiet))
        }
        .padding(10).background(Color(Look.card), in: .rect(cornerRadius: 10))
    }

    private func details(_ r: RamFacts, loaded: ModelInfo?) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            row("Model", r.model)
            row("Everything else", r.used - r.model)
            row("Free", r.total - r.used)
            row("Swap", r.swap)
            if loaded != nil {
                Divider()
                Button("Unload model") {
                    model.unload()
                    open = false
                }
            }
        }
        .padding(12).frame(width: 240)
    }

    private func row(_ name: String, _ bytes: UInt64) -> some View {
        HStack {
            Text(name)
            Spacer()
            Text("\(RamFacts.gb(bytes)) GB").monospacedDigit()
        }
    }

    private func dot(_ d: RamFacts.Dot) -> NSColor {
        switch d {
        case .working: Look.blue
        case .needsYou: Look.amber
        case .idle: Look.quiet
        }
    }

    private func bar(_ t: RamFacts.Tone) -> NSColor {
        switch t {
        case .normal: Look.pair(0xD6D6D6, 0x3A3A3A)
        case .amber: Look.amber
        case .red: Look.red
        }
    }
}

/// The context ring beside the model menu (UI.md section 9). Click for the parts.
struct ContextRing: View {
    let facts: RingFacts
    var summarise: (() -> Void)?
    @State private var open = false

    var body: some View {
        Button {
            open.toggle()
        } label: {
            ZStack {
                Circle().stroke(Color(Look.lines), lineWidth: 2.5)
                Circle().trim(from: 0, to: facts.share).stroke(Color(colour), lineWidth: 2.5).rotationEffect(
                    .degrees(-90))
            }
            .frame(width: 14, height: 14).contentShape(.circle)  // its middle takes clicks too
        }
        .buttonStyle(.plain)
        .help(facts.summary)
        .accessibilityLabel("Context: \(facts.summary)")
        .popover(isPresented: $open, arrowEdge: .top) {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text(facts.summary)
                    Spacer()
                    Text("\(Int((facts.share * 100).rounded()))%")
                }
                .zfont(.headline)
                ForEach(facts.parts, id: \.0) { p in
                    HStack {
                        Text(p.0)
                        Spacer()
                        Text(RingFacts.k(p.1)).monospacedDigit()
                    }
                }
                if let summarise {
                    Button("Summarise older messages") {
                        summarise()
                        open = false
                    }
                    .help("The model gets a summary instead; you still see every message")
                }
            }
            .padding(12).frame(width: 260)
        }
    }

    private var colour: NSColor {
        switch facts.tone {
        case .blue: Look.blue
        case .amber: Look.amber
        case .red: Look.red
        }
    }
}

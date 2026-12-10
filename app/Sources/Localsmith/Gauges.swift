import Foundation

/// The RAM card's numbers (UI.md section 10), worked out from the core's memory event.
struct RamFacts: Equatable {
    enum Dot: Equatable { case working, needsYou, idle }
    enum Tone: Equatable { case normal, amber, red }

    let total: UInt64
    let used: UInt64
    let model: UInt64
    let swap: UInt64
    let swapGrowing: Bool
    let tone: Tone
    let dot: Dot

    init(_ m: MemoryEvent, total: UInt64, chats: [ChatSummary]) {
        self.total = total
        used = total > m.free ? total - m.free : 0
        model = min(m.engine, used)
        swap = m.swap
        swapGrowing = m.swapGrowing
        tone = m.pressure == .critical ? .red : m.pressure == .warn ? .amber : .normal
        if chats.contains(where: { $0.state == .waiting }) {
            dot = .needsYou
        } else if chats.contains(where: { [.loading, .working].contains($0.state) }) {
            dot = .working
        } else {
            dot = .idle
        }
    }

    /// The bar's two greys, as shares of all memory: the model, and everything else.
    var shares: (model: Double, other: Double) {
        guard total > 0 else { return (0, 0) }
        return (Double(model) / Double(total), Double(used - model) / Double(total))
    }

    var summary: String { "\(RamFacts.gb(used)) of \(RamFacts.gb(total)) GB" }

    var dotWord: String {
        switch dot {
        case .working: "Working"
        case .needsYou: "Needs you"
        case .idle: "Idle"
        }
    }

    /// Whole gigabytes, or one decimal under 10.
    static func gb(_ bytes: UInt64) -> String {
        let g = Double(bytes) / 1_073_741_824
        return g < 10 ? String(format: "%.1f", g) : String(Int(g.rounded()))
    }
}

/// The context ring (UI.md section 9).
struct RingFacts: Equatable {
    enum Tone: Equatable { case blue, amber, red }

    let used: UInt32
    let limit: UInt32
    let estimated: Bool
    let parts: [(String, UInt32)]

    init(_ c: ContextEvent) {
        used = c.used
        limit = c.limit
        estimated = c.estimated
        let named = [
            ("App and tools", c.parts.app), ("Project notes", c.parts.notes), ("Messages", c.parts.messages),
            ("Files and @file", c.parts.files), ("Command output", c.parts.output),
        ]
        parts = named.filter { $0.1 > 0 } + [("Free", c.limit > c.used ? c.limit - c.used : 0)]
    }

    var share: Double { limit == 0 ? 0 : min(1, Double(used) / Double(limit)) }

    /// Blue, then amber at 70%, red at 90%.
    var tone: Tone { share >= 0.9 ? .red : share >= 0.7 ? .amber : .blue }

    var summary: String {
        "\(RingFacts.k(used)) of \(RingFacts.k(limit)) tokens" + (estimated ? ", estimated" : "")
    }

    static func == (a: RingFacts, b: RingFacts) -> Bool {
        a.used == b.used && a.limit == b.limit && a.estimated == b.estimated
            && a.parts.map(\.0) == b.parts.map(\.0) && a.parts.map(\.1) == b.parts.map(\.1)
    }

    /// 11.2k, 32k, or the plain number under 1,000. Context sizes such as 32,768 are 32k.
    static func k(_ n: UInt32) -> String {
        if n < 1000 { return "\(n)" }
        if n % 1024 == 0 { return "\(n / 1024)k" }
        let v = Double(n) / 1000
        return v.rounded() == v || v >= 100 ? "\(Int(v.rounded()))k" : String(format: "%.1fk", v)
    }
}

extension AppModel {
    /// The window was hidden or shown: the core stops or starts its memory readings (F4).
    /// Says so only when it changes, and only once the core is running: the window can be hidden
    /// before the core starts, and asking then put up "The core isn't running" (7 Dec).
    func windowShown(_ shown: Bool) {
        windowVisible = shown
        tellMemoryWatch()
    }

    /// The core started: it reads memory until told otherwise, so tell it if the window is hidden.
    func coreStarted() {
        coreRunning = true
        coreRan = true
        memoryWatched = true
        let held = starting
        starting = []
        for (a, failed, then) in held { ask(a, failed: failed, then: then) }
        tellMemoryWatch()
    }

    func coreStopped() {
        coreRunning = false
    }

    private func tellMemoryWatch() {
        guard coreRunning, windowVisible != memoryWatched else { return }
        memoryWatched = windowVisible
        ask(.memoryWatch(on: windowVisible)) { _ in }
    }
}

import AppKit
import SwiftUI

/// Whether the model in use is loaded, and if not, what sending will do. The line under the box
/// named a model whether or not it was loaded, and that it didn't fit came only after sending
/// (31 Dec).
enum LoadState: Equatable {
    /// The models aren't listed yet.
    case unknown
    /// This Mac doesn't list it: deleted, or its engine is off.
    case missing
    /// With how long it took last time, in thousandths of a second.
    case loaded
    case loading(UInt64?)
    case willLoad(UInt64?)
    case noRoom(ModelFit)

    /// What follows the model's name; nothing when it's ready.
    var words: String? {
        switch self {
        case .unknown, .loaded: nil
        case .missing: "not available now"
        case .loading(let ms): "loading" + LoadState.about(ms)
        case .willLoad(let ms): "loads when you send" + LoadState.about(ms)
        case .noRoom(let f): f.fit == "over_gpu" ? "too big for this Mac" : "not enough memory"
        }
    }

    /// The mark before the name, in the sidebar's shapes: filled, empty or a triangle.
    var mark: (symbol: String, colour: NSColor)? {
        switch self {
        case .unknown: nil
        case .loaded: ("circle.fill", Look.green)
        case .loading: ("circle.fill", Look.blue)
        case .willLoad: ("circle", Look.quiet)
        case .missing, .noRoom: ("triangle.fill", Look.amber)
        }
    }

    /// ", about 20 s": to the nearest 5 from 10 seconds up, as each load differs a little.
    static func about(_ ms: UInt64?) -> String {
        guard let ms else { return "" }
        let s = max(1, Int((Double(ms) / 1000).rounded()))
        return ", about \(s < 10 ? s : Int((Double(s) / 5).rounded()) * 5) s"
    }
}

/// Whether the model in use fits now, asked while it isn't loaded.
struct Room: Equatable {
    let model: String
    let fit: ModelFit
    /// It fitted once since it didn't. The mark goes at the second, so it doesn't flicker.
    var easing = false
}

extension AppModel {
    func loadState() -> LoadState {
        let id = current.model
        guard !models.isEmpty, !id.isEmpty else { return .unknown }
        guard let m = models.first(where: { $0.model == id }) else { return .missing }
        if m.loaded { return .loaded }
        if case .chat(let c) = screen, chats.first(where: { $0.chat == c })?.state == .loading {
            return .loading(m.loadMs)
        }
        if let r = room, r.model == id, !r.fit.fits { return .noRoom(r.fit) }
        return .willLoad(m.loadMs)
    }

    /// Asks whether the model in use would load now, unless it's loaded already. The same check
    /// loading makes; nothing is loaded.
    func checkRoom() {
        let id = current.model
        guard screen != .mission, canAsk, let m = models.first(where: { $0.model == id }), !m.loaded else {
            if room != nil { room = nil }
            return
        }
        roomAsked = now()
        let answered: @MainActor (Reply) -> Void = { [weak self] r in
            guard let self, case .fit(let f) = r, current.model == id else { return }
            let last = room?.model == id ? room : nil
            if f.fits, let last, !last.fit.fits, !last.easing {
                room?.easing = true
                return
            }
            room = Room(model: id, fit: f)
        }
        ask(.modelFit(model: id), failed: { _ in }, then: answered)  // loading checks again anyway
    }

    /// Memory changes all the time, so it's asked again every 5 seconds while the window shows.
    func memoryChanged() {
        if now().timeIntervalSince(roomAsked) >= 5 { checkRoom() }
    }
}

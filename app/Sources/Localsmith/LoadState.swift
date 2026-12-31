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
    /// You chose Load Anyway for the next message.
    case anyway
    case noRoom(ModelFit)

    /// What follows the model's name; nothing when it's ready.
    var words: String? {
        switch self {
        case .unknown, .loaded: nil
        case .missing: "not available now"
        case .loading(let ms): "loading" + LoadState.about(ms)
        case .willLoad(let ms): "loads when you send" + LoadState.about(ms)
        case .anyway: "loads anyway when you send"
        case .noRoom(let f): f.fit == "over_gpu" ? "too big for this Mac" : "not enough memory"
        }
    }

    /// The mark before the name, in the sidebar's shapes: filled, empty or a triangle.
    var mark: (symbol: String, colour: NSColor)? {
        switch self {
        case .unknown: nil
        case .loaded: ("circle.fill", Look.green)
        case .loading: ("circle.fill", Look.blue)
        case .willLoad, .anyway: ("circle", Look.quiet)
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
    /// A tested model that does fit, best first.
    var instead: String?
    /// It fitted once since it didn't. The warning goes at the second, so it doesn't flicker.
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
        if screen == .new ? newAnyway : anywayChats.contains(where: { screen == .chat($0) }) { return .anyway }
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
            room = Room(model: id, fit: f, instead: f.fits ? nil : last?.instead)
            if !f.fits { findInstead(of: id) }
        }
        ask(.modelFit(model: id), failed: { _ in }, then: answered)  // loading checks again anyway
    }

    /// Memory changes all the time, so it's asked again every 5 seconds while the window shows.
    func memoryChanged() {
        if now().timeIntervalSince(roomAsked) >= 5 { checkRoom() }
    }

    /// The best tested model that fits now, if there's one, to offer in its place.
    private func findInstead(of id: String) {
        let ready = models.filter { $0.usable && $0.model != id }.sorted { $0.score > $1.score }.map(\.model)
        func next(_ rest: ArraySlice<String>) {
            guard let m = rest.first else {
                if room?.model == id { room?.instead = nil }
                return
            }
            let answered: @MainActor (Reply) -> Void = { [weak self] r in
                guard let self, room?.model == id else { return }
                if case .fit(let f) = r, f.fits { room?.instead = m } else { next(rest.dropFirst()) }
            }
            ask(.modelFit(model: m), failed: { _ in }, then: answered)
        }
        next(ready[...])
    }

    /// The chat's last task failed for want of memory: its row under the message has the button.
    var failedForRoom: Bool {
        guard case .chat(let c) = screen, let last = messages[c]?.last(where: { $0.role == .user }) else {
            return false
        }
        return last.state == .failed && ChatRow.fix(last.why, fitsNow: false) == ChatRow.loadAnyway
    }

    /// The warning above the box, before you send. Not while a task runs or you're choosing a model.
    var roomNote: Room? {
        guard case .noRoom = loadState(), notFitting == nil, let r = room else { return nil }
        if case .chat(let c) = screen, activeTask(in: c) != nil { return nil }
        return failedForRoom && r.instead == nil ? nil : r
    }

    /// The button beside why a task failed.
    func fixFailure(_ fix: String, in chat: UInt64) {
        switch fix {
        case ChatRow.loadAnyway: resume(chat, anyway: true)  // red pressure still refuses
        case ChatRow.tryAgain: resume(chat)
        default:
            settingsTab = .models
            showSettings?()
        }
    }
}

/// "Qwen 4 35B won't fit in memory now", with what you can do about it before you send.
struct RoomNote: View {
    @Bindable var model: AppModel

    var body: some View {
        if let r = model.roomNote {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    says(r).frame(minWidth: 280, idealWidth: 280, maxWidth: .infinity, alignment: .leading)
                    buttons(r)
                }
                VStack(alignment: .leading, spacing: 8) {  // beside an open panel
                    says(r).frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: 10) { buttons(r) }
                }
            }
            .padding(10).background(RoundedRectangle(cornerRadius: 8).fill(Color(Look.card)))
            .accessibilityElement(children: .contain)
        }
    }

    private func says(_ r: Room) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Image(systemName: "memorychip").foregroundStyle(Color(Look.amber))
            VStack(alignment: .leading, spacing: 2) {
                Text(RoomNote.title(r.fit, model.name(r.model))).zfont(.callout, weight: .semibold)
                Text(RoomNote.words(r.fit)).zfont(.callout).foregroundStyle(Color(Look.quiet))
            }
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    @ViewBuilder private func buttons(_ r: Room) -> some View {
        if let other = r.instead {
            Button("Use \(model.name(other))") { model.choose(model: other) }.fixedSize()
                .help("The best tested model that fits now")
        }
        if r.fit.fit == "too_big", !model.failedForRoom {
            Button("Load Anyway") { model.take(r.model, anyway: true) }.fixedSize()
        }
    }

    static func title(_ f: ModelFit, _ name: String) -> String {
        f.fit == "over_gpu" ? "\(name) is too big for this Mac" : "\(name) won't fit in memory now"
    }

    static func words(_ f: ModelFit) -> String {
        switch f.fit {
        case "too_big":
            "It \(f.why ?? "needs more memory than macOS can free now"). Close some apps first. Loading it anyway "
                + "may slow the Mac while macOS squeezes your other apps."
        case "red": "Memory pressure is red. Close some apps first."
        default: "It \(f.why ?? "needs more memory than this Mac has")."
        }
    }
}

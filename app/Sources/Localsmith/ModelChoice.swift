import Foundation

/// The model menu's choices (UI.md section 8): which model and effort a screen uses, and changing them.
extension AppModel {
    func loadModels() {
        ask(.modelList) { [weak self] r in
            guard case .models(let list) = r else { return }
            self?.models = list
        }
        ask(.settingsGet) { [weak self] r in
            guard case .settings(let s) = r else { return }
            self?.settings = s
            self?.noticeEngine()
        }
    }

    /// The model and effort the current screen sends with: the chat's own, or on New what you chose,
    /// else the defaults.
    var current: (model: String, effort: Effort?) {
        if case .chat(let id) = screen, let c = chats.first(where: { $0.chat == id }) {
            return (c.model, c.effort)
        }
        let model = newModel ?? settings["default_model"] ?? ""
        return (model, newEffort ?? Effort(rawValue: settings["default_effort"] ?? ""))
    }

    /// The efforts a model offers; empty hides Effort.
    func efforts(_ model: String) -> [Effort] {
        models.first { $0.model == model }?.efforts ?? []
    }

    /// The effort that's sent: only one the model offers, else its first, else none.
    func shownEffort() -> Effort? {
        let (model, effort) = current
        let has = efforts(model)
        if let effort, has.contains(effort) { return effort }
        return has.first
    }

    /// The menu's rows: builds of one model together. Ready (a build passed 2 in 3 test tasks
    /// and fits), best first; then More, as found.
    func groups() -> (ready: [ModelGroup], more: [ModelGroup]) {
        var order: [String] = []
        var builds: [String: [ModelInfo]] = [:]
        for m in models {
            if builds[m.name] == nil { order.append(m.name) }
            builds[m.name, default: []].append(m)
        }
        let all = order.map { ModelGroup(name: $0, builds: builds[$0]!) }
        let ready = all.filter(\.ready).sorted { $0.score > $1.score }
        return (ready, all.filter { !$0.ready })
    }

    func name(_ model: String) -> String {
        models.first { $0.model == model }?.name ?? model
    }

    /// Another chat is working, so a new model loads only when you send.
    var busyElsewhere: Bool {
        chats.contains { c in
            [.loading, .working].contains(c.state) && screen != .chat(c.chat)
        }
    }

    /// Asks first whether it fits now. If not, you're asked (`notFitting`); otherwise it's taken.
    /// If the core can't say, it's taken: loading checks again.
    func choose(model: String) {
        guard canAsk else { return take(model) }
        let fitted: @MainActor (Reply) -> Void = { [weak self] r in
            guard let self else { return }
            if case .fit(let f) = r, !f.fits {
                notFitting = (model, f)
            } else {
                take(model)
            }
        }
        ask(.modelFit(model: model), failed: { [weak self] _ in self?.take(model) }, then: fitted)
    }

    /// The model you picked, for this chat or New. `anyway`: you chose Load Anyway.
    func take(_ model: String, anyway: Bool = false) {
        notFitting = nil
        let keep = shownEffort()
        let effort = efforts(model).contains(keep ?? .low) ? keep : efforts(model).first
        switch screen {
        case .new:
            (newModel, newEffort, newAnyway) = (model, effort, anyway)
        case .chat(let id):
            ask(.chatSet(chat: id, model: model, effort: effort, anyway: anyway)) { [weak self] _ in self?.refresh() }
        case .mission: break
        }
    }

    /// Unloads Localsmith's model; the core refuses while a reply runs.
    func unload() {
        ask(.modelUnload) { [weak self] _ in self?.loadModels() }
    }

    func choose(effort: Effort) {
        switch screen {
        case .new: newEffort = effort
        case .chat(let id): ask(.chatSet(chat: id, effort: effort)) { [weak self] _ in self?.refresh() }
        case .mission: break
        }
    }
}

/// One model and its builds on this Mac.
struct ModelGroup: Equatable {
    let name: String
    let builds: [ModelInfo]

    var ready: Bool { builds.contains(where: \.usable) }
    /// The best build's score, counting how many tasks back it: 28 of 30 beats 3 of 3.
    var score: Double { builds.filter(\.usable).map(\.score).max() ?? -1 }

    /// What the row picks: the build in use, else the best ready one, else the first.
    func pick(current: String) -> ModelInfo {
        builds.first { $0.model == current } ?? builds.filter(\.usable).max { $0.score < $1.score } ?? builds[0]
    }
}

extension ModelInfo {
    /// Checked at 2 in 3 or better, and under the graphics chip's limit.
    var usable: Bool { fits && (checked?.ready ?? false) }
    var score: Double { checked.map { Double($0.passed + 1) / Double($0.of + 2) } ?? 0 }
}

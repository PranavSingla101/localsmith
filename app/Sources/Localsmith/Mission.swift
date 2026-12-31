import Foundation

/// Mission Control (UI.md section 5, F19): the opening page. What it shows comes from the core,
/// already in order; the app only lays it out. It can't approve anything: Review opens the chat.
extension AppModel {
    /// Asks for the page. While one ask is out, another waits for its answer, so a burst of
    /// task events asks twice at most. Git is read again only while the page shows; elsewhere the
    /// saved facts are enough for the Dock's number.
    func loadMission() {
        guard !missionAsking else {
            missionAgain = true
            return
        }
        missionAsking = coreRunning
        let failed: @MainActor (Problem) -> Void = { [weak self] p in
            self?.problem = p.text
            self?.missionAnswered(nil)
        }
        let saved = screen != .mission || closed
        if !saved { missionRead = now() }
        ask(.missionGet(saved: saved), failed: failed) { [weak self] r in
            guard case .mission(let f) = r else { return self?.missionAnswered(nil) ?? () }
            if !saved { self?.missionChecking = Set(f.projects.map(\.id)) }
            self?.missionAnswered(f)
        }
    }

    /// You came back to the app with the page open: it's read again, or the morning would show last
    /// night's facts. Once a minute at most, as each read goes through every project's files.
    func cameToFront() {
        guard coreRunning, screen == .mission, !closed, now().timeIntervalSince(missionRead) >= 60 else { return }
        loadMission()
    }

    private func missionAnswered(_ facts: MissionFacts?) {
        if let facts { mission = facts }
        missionAsking = false
        if missionAgain {
            missionAgain = false
            loadMission()
        }
    }

    /// A task or approval changed: the page is read again, once it has been read at all.
    func missionChanged() {
        if mission != nil { loadMission() }
    }

    /// Git read again for one project: its facts, and the order as it now stands.
    func applyMission(_ e: MissionEvent) {
        missionChecking.remove(e.project.id)
        guard var f = mission else { return }
        if let i = f.projects.firstIndex(where: { $0.id == e.project.id }) {
            f.projects[i] = e.project
        } else {
            f.projects.append(e.project)
        }
        (f.order, f.heading) = (e.order, e.heading)
        mission = f
    }

    /// How many things need you: approvals, failed tasks and your notes' items (ranks 1–3).
    var needsYou: Int { mission?.order.filter { $0.rank <= 3 }.count ?? 0 }

    // MARK: Buttons

    /// Review and Open: the chat, at its approval panel if one waits. No answer is given here.
    func openItem(_ a: Attention) {
        if let chat = a.chat { open(.chat(chat)) }
    }

    /// `×`: a notes item until tomorrow (or until it changes), a finished task for good.
    /// Approvals and failed tasks have none.
    func hide(_ a: Attention) {
        switch a.kind {
        case "notes": hide(key: a.key, until: Self.tomorrow(after: now()))
        case "unseen": hide(key: a.key, until: nil)
        default: return
        }
    }

    func clearDone(_ t: MissionTask) {
        hide(key: "done:\(t.message)", until: nil)
    }

    private func hide(key: String, until: UInt64?) {
        mission?.order.removeAll { $0.key == key }  // gone at once; the core's order follows
        if key.hasPrefix("done:") { mission?.done.removeAll { "done:\($0.message)" == key } }
        ask(.missionHide(key: key, until: until)) { [weak self] _ in self?.loadMission() }
    }

    /// Local midnight after `date`, as the core's clock counts.
    static func tomorrow(after date: Date) -> UInt64 {
        let cal = Calendar.current
        let next = cal.date(byAdding: .day, value: 1, to: cal.startOfDay(for: date)) ?? date
        return UInt64(next.timeIntervalSince1970)
    }

    /// Continue: the project's last chat, or New in it, with a short brief in the message box.
    /// Nothing runs until you send; text you were writing there stays.
    func continueProject(_ p: MissionProject) {
        let brief = Self.brief(p, checking: missionChecking.contains(p.id))
        if let c = chats.first(where: { $0.project == p.id }) {
            if (drafts[.chat(c.chat)] ?? "").isEmpty { drafts[.chat(c.chat)] = brief }
            open(.chat(c.chat))
        } else {
            newProject = p.id
            if (drafts[.new] ?? "").isEmpty { drafts[.new] = brief }
            open(.new)
        }
    }

    /// The brief: only facts the page shows, each from git, your notes or a check. While git and
    /// the notes are being read again, what they last said is left out: it may no longer be true
    /// (it told the model "10 uncommitted" when there were none, 22 Dec).
    static func brief(_ p: MissionProject, checking: Bool = false) -> String {
        var lines = ["Let's continue in \(p.name)."]
        if !checking, let b = p.branch {
            let work = [
                p.uncommitted.flatMap { $0 > 0 ? "\($0) uncommitted" : nil },
                p.unpushed.flatMap { $0 > 0 ? "\($0) unpushed" : nil },
            ].compactMap { $0 }
            lines.append(
                "On \(b)" + (work.isEmpty ? ", nothing uncommitted." : ": " + work.joined(separator: ", ") + "."))
        }
        if !checking, let c = p.commit { lines.append("Last commit: \(c)") }
        if let n = p.next, !(checking && n.from == "notes") { lines.append("Next (\(n.source)): \(n.text)") }
        if let t = p.tests, !t.result.stale, t.result.end == .failed {
            lines.append("Tests failed last time (\(t.result.command)).")
        } else if p.warning == "Tests failed" {
            lines.append("Tests failed last time.")
        }
        if !checking, let c = p.notes?.conflicts.first { lines.append("Notes may be out of date: \(c)") }
        return lines.joined(separator: "\n")
    }

    /// Run tests: the check command, in the sandbox, with no model. Off until one is set.
    func runTests(_ project: UInt64) {
        guard testing[project] == nil else { return }
        testing[project] = "waiting"
        let failed: @MainActor (Problem) -> Void = { [weak self] p in
            self?.testing[project] = nil
            self?.problem = p.text
        }
        ask(.projectCheck(project: project), failed: failed) { [weak self] r in
            guard let self else { return }
            testing[project] = nil
            guard case .tests(let done) = r, let i = mission?.projects.firstIndex(where: { $0.id == project })
            else { return }
            mission?.projects[i].tests = done.tests
            loadMission()  // the warning may change
        }
    }

    func checkCommand(_ project: UInt64) -> String? {
        projects.first { $0.project == project }?.check
    }

    // MARK: Layout

    /// A project's second line: its next step, else what's off in its notes, else its last commit.
    static func under(_ p: MissionProject) -> String {
        if let n = p.next { return "Next: \(n.label.replacing("`", with: ""))" }
        if let c = p.notes?.conflicts.first { return "Notes: \(c)" }
        return p.commit.map { "Last: \($0)" } ?? ""
    }

    /// The words beside a project's name, if any. While it's read again an old warning says so, and
    /// isn't amber.
    static func warning(_ p: MissionProject, checking: Bool) -> String? {
        checking ? p.warning.map { "\($0) · checking…" } : p.warning
    }

    /// The page's sections, each in the core's order. Projects: work left for 3 days first,
    /// then the rest; quiet ones go under "Show N more".
    struct MissionPage: Equatable {
        var needs: [Attention] = []
        var running: [MissionTask] = []
        var done: [MissionTask] = []
        var projects: [MissionProject] = []
        var quiet: [MissionProject] = []
    }

    static func page(_ f: MissionFacts) -> MissionPage {
        let unseen = Set(f.order.filter { $0.kind == "unseen" }.compactMap(\.message))
        let asking = Set(f.order.filter { $0.kind == "approval" }.compactMap(\.message))
        var page = MissionPage(
            needs: f.order.filter { $0.rank <= 3 },
            running: f.running.filter { !asking.contains($0.message) },  // it's under Needs you already
            done: f.done.filter { unseen.contains($0.message) })  // once seen, it's old news
        let left = f.order.filter { $0.kind == "left" }.compactMap(\.project)
        let first = left.compactMap { id in f.projects.first { $0.id == id } }
        let rest = f.projects.filter { !left.contains($0.id) }
        page.projects = first + rest.filter { $0.quiet != true }
        page.quiet = rest.filter { $0.quiet == true }
        return page
    }

    /// What the pointer over a project says: its facts, each with where it came from, and what's off.
    static func tip(_ p: MissionProject, now: Date) -> String {
        let facts = details(p, now: now).map { "\($0.name): \($0.text) (\($0.source))" }
        let off = (p.notes?.conflicts ?? []).map { "Notes disagree: \($0)" }
        return ([p.why].compactMap { $0 } + facts + off).joined(separator: "\n")
    }

    /// Only what's known. Uncommitted work is beside the name already.
    static func details(_ p: MissionProject, now: Date) -> [MissionFact] {
        var out: [MissionFact] = []
        if let n = p.next {
            out.append(MissionFact(name: "Next", text: n.text.replacing("`", with: ""), source: n.source))
        }
        if let c = p.commit {
            let when = p.committed.map { " · \(ago($0, now: now))" } ?? ""
            // Read again each time the page opens, so when matters only if that failed.
            let read = p.why == nil ? nil : p.read.map { ", read \(ago($0, now: now)) earlier" }
            out.append(
                MissionFact(
                    name: "Last", text: c + when, source: (p.branch.map { "git, on \($0)" } ?? "git") + (read ?? "")))
        }
        return out
    }

    /// "now", "12 min", "3 h", "2 days": how long ago, short.
    static func ago(_ at: UInt64, now: Date) -> String {
        let s = max(0, Int(now.timeIntervalSince1970) - Int(at))
        switch s {
        case ..<60: return "now"
        case ..<3600: return "\(s / 60) min"
        case ..<86400: return "\(s / 3600) h"
        default: return s / 86400 == 1 ? "1 day" : "\(s / 86400) days"
        }
    }
}

/// One fact about a project, with where it came from.
struct MissionFact: Equatable {
    let name: String
    let text: String
    let source: String
}

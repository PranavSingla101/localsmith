import AppKit
import SwiftUI

/// Mission Control's page (UI.md section 5): the heading, then Needs you, Running, Done and
/// Projects, each one rounded group, empty ones hidden. Two-line rows, one button each.
struct MissionView: View {
    @Bindable var model: AppModel
    @State private var opened: Set<UInt64> = []
    @State private var showQuiet = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                if let f = model.mission {
                    let page = AppModel.page(f)
                    Text(f.heading).font(.title2).padding(.bottom, 4)
                    if !page.needs.isEmpty { group { ForEach(page.needs, id: \.key) { needRow($0) } } }
                    if !page.running.isEmpty {
                        section("Running") { ForEach(page.running, id: \.message) { runningRow($0) } }
                    }
                    if !page.done.isEmpty {
                        section("Done") { ForEach(page.done, id: \.message) { doneRow($0, new: page.unseen) } }
                    }
                    projectsSection(page)
                } else {
                    Text("Reading…").foregroundStyle(Color(Look.quiet))
                }
            }
            .frame(maxWidth: Look.column, alignment: .leading).padding(24).frame(maxWidth: .infinity)
        }
    }

    // MARK: Sections

    private func section<C: View>(_ title: String, @ViewBuilder _ rows: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.headline).foregroundStyle(Color(Look.quiet))
            group(rows)
        }
    }

    private func group<C: View>(@ViewBuilder _ rows: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 0) { rows() }
            .padding(.vertical, 4)
            .background(RoundedRectangle(cornerRadius: 10).fill(Color(Look.card)))
    }

    @ViewBuilder private func projectsSection(_ page: AppModel.MissionPage) -> some View {
        if !page.projects.isEmpty || !page.quiet.isEmpty {
            section("Projects") {
                ForEach(page.projects, id: \.id) { projectRow($0) }
                if showQuiet { ForEach(page.quiet, id: \.id) { projectRow($0) } }
            }
            if !page.quiet.isEmpty {
                Button(showQuiet ? "Show fewer" : "Show \(page.quiet.count) more") { showQuiet.toggle() }
                    .buttonStyle(.plain).foregroundStyle(Color.accentColor)
                    .help("Projects with no task, commit, notes change or Run tests for 14 days")
            }
        }
    }

    // MARK: Rows

    private func needRow(_ a: Attention) -> some View {
        let (symbol, colour) = a.kind == "failed" ? ("xmark", Look.red) : ("triangle.fill", Look.amber)
        var under = [projectName(a.project)]
        if let at = a.at { under.append(AppModel.ago(at, now: model.now())) }
        if a.kind == "failed" { under.append(a.source ?? "failed") }
        if a.kind == "notes" {
            under.append("your notes")
            if let d = a.date { under.append(d) }
        }
        return MissionRow(
            symbol: symbol, colour: colour, word: a.kind == "failed" ? "Failed" : "Needs you", title: a.title,
            under: under.compactMap { $0 }.joined(separator: " · "),
            help: a.source.map { a.kind == "notes" ? "From \($0)" : $0 },
            button: a.kind == "notes" ? nil : (a.kind == "approval" ? "Review" : "Open"),
            action: { model.openItem(a) },
            hide: a.kind == "notes" ? { model.hide(a) } : nil, hideHelp: "Hide until tomorrow, or until it changes")
    }

    private func runningRow(_ t: MissionTask) -> some View {
        let queued = t.state == "queued"
        let under = [projectName(t.project), queued ? "next" : AppModel.ago(t.at, now: model.now())]
        return MissionRow(
            symbol: queued ? "circle" : "circle.fill", colour: queued ? Look.quiet : Look.blue,
            word: queued ? "Queued" : "Running", title: t.title,
            under: under.compactMap { $0 }.joined(separator: " · "),
            button: nil, action: { model.open(.chat(t.chat)) },
            stop: queued ? nil : { model.stop(message: t.message) },
            hide: queued ? { model.stop(message: t.message) } : nil, hideHelp: "Remove from the queue")
    }

    private func doneRow(_ t: MissionTask, new: Set<UInt64>) -> some View {
        let unseen = new.contains(t.message)
        let under = [projectName(t.project), AppModel.ago(t.at, now: model.now()), unseen ? "not seen" : nil]
        return MissionRow(
            symbol: "checkmark", colour: Look.green, word: "Done", title: t.title,
            under: under.compactMap { $0 }.joined(separator: " · "), bold: unseen,
            button: "See", action: { model.open(.chat(t.chat)) },
            hide: { model.clearDone(t) }, hideHelp: "Clear")
    }

    private func projectRow(_ p: MissionProject) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            MissionRow(
                symbol: opened.contains(p.id) ? "chevron.down" : "chevron.right", colour: Look.quiet,
                word: opened.contains(p.id) ? "Close details" : "Details", title: p.name,
                under: p.notes?.next.map { "Next: \($0.text)" } ?? (p.quiet == true ? "Quiet for 14 days" : ""),
                warning: p.warning, button: "Continue", action: { model.continueProject(p) },
                tap: { if opened.remove(p.id) == nil { opened.insert(p.id) } })
            if opened.contains(p.id) {
                ProjectDetails(model: model, project: p).padding(.leading, 40).padding([.trailing, .bottom], 12)
            }
        }
    }

    private func projectName(_ id: UInt64?) -> String? {
        guard let id else { return nil }
        return model.mission?.projects.first { $0.id == id }?.name ?? model.projects.first { $0.project == id }?.name
    }
}

/// One two-line row: a symbol, the title and what's under it, one button, and `×` on hover.
struct MissionRow: View {
    let symbol: String
    let colour: NSColor
    let word: String
    let title: String
    let under: String
    var help: String? = nil
    var warning: String? = nil
    var bold = false
    let button: String?
    let action: () -> Void
    var stop: (() -> Void)? = nil
    var tap: (() -> Void)? = nil
    var hide: (() -> Void)? = nil
    var hideHelp = ""
    @State private var hovering = false

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Image(systemName: symbol).font(.system(size: 11, weight: .bold)).foregroundStyle(Color(colour))
                .frame(width: 16).padding(.top, 3).accessibilityLabel(word)
            VStack(alignment: .leading, spacing: 2) {
                HStack {
                    Text(title).fontWeight(bold ? .semibold : .regular).lineLimit(1)
                    if let warning {
                        Text(warning).font(.caption).foregroundStyle(Color(Look.amber))
                    }
                }
                if !under.isEmpty {
                    Text(under).font(.caption).foregroundStyle(Color(Look.quiet)).lineLimit(1)
                }
            }
            .help(help ?? "")
            Spacer()
            if let hide, hovering {
                Button(action: hide) { Image(systemName: "xmark") }.buttonStyle(.plain)
                    .foregroundStyle(Color(Look.quiet)).help(hideHelp).accessibilityLabel(hideHelp)
            }
            if let stop {
                Button(action: stop) { Image(systemName: "stop.fill") }.buttonStyle(.plain)
                    .help("Stop this task").accessibilityLabel("Stop")
            }
            if let button { Button(button, action: action) }
        }
        .padding(.horizontal, 12).padding(.vertical, 7)
        .contentShape(Rectangle())
        .onTapGesture { (tap ?? action)() }
        .onHover { hovering = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAction(named: "Hide") { hide?() }
    }
}

/// A project opened on the page: Last, Next, Changes and Tests, each with where it came from,
/// and Run tests.
struct ProjectDetails: View {
    @Bindable var model: AppModel
    let project: MissionProject

    var body: some View {
        let p = project
        VStack(alignment: .leading, spacing: 6) {
            if let why = p.why { Text(why).font(.caption).foregroundStyle(Color(Look.amber)) }
            fact(
                "Last", p.commit.map { c in p.committed.map { "\(c) · \(AppModel.ago($0, now: model.now()))" } ?? c },
                source: "git" + (p.read.map { ", read \(AppModel.ago($0, now: model.now())) ago" } ?? ""))
            fact("Next", p.notes?.next?.text, source: p.notes?.next.map { "\($0.file), line \($0.line)" })
            fact("Changes", changes(p), source: "git")
            ForEach(p.notes?.conflicts ?? [], id: \.self) { c in
                Text("Notes disagree: \(c)").font(.caption).foregroundStyle(Color(Look.amber))
            }
            tests(p)
        }
    }

    private func fact(_ name: String, _ value: String?, source: String?) -> some View {
        HStack(alignment: .firstTextBaseline) {
            Text(name).font(.caption).foregroundStyle(Color(Look.quiet)).frame(width: 60, alignment: .leading)
            Text(value ?? "Not known").font(.callout).textSelection(.enabled)
            if let source, value != nil { Text(source).font(.caption).foregroundStyle(Color(Look.quiet)) }
        }
    }

    private func changes(_ p: MissionProject) -> String? {
        guard p.git == "yes" else { return p.git == "none" ? "No git" : nil }
        var parts = ["on \(p.branch ?? "no branch")"]
        parts.append("\(p.uncommitted ?? 0) uncommitted")
        parts.append("\(p.unpushed ?? 0) unpushed")
        return parts.joined(separator: ", ")
    }

    private func tests(_ p: MissionProject) -> some View {
        let state = model.testing[p.id]
        let check = model.checkCommand(p.id)
        return HStack(alignment: .firstTextBaseline) {
            Text("Tests").font(.caption).foregroundStyle(Color(Look.quiet)).frame(width: 60, alignment: .leading)
            if let state {
                Text(state == "running" ? "Running \(check ?? "")…" : "Waiting for a task to finish changing files")
                    .font(.callout)
            } else if let t = p.tests {
                Text(Self.result(t)).font(.callout).foregroundStyle(Color(Self.colour(t)))
                    .help(String(t.output.suffix(2000)))
                Text("Run tests, \(AppModel.ago(t.at, now: model.now())) ago").font(.caption)
                    .foregroundStyle(Color(Look.quiet))
            } else {
                Text("Not run").font(.callout)
            }
            Spacer()
            Button("Run tests") { model.runTests(p.id) }
                .disabled(check == nil || state != nil)
                .help(check.map { "Runs \($0) in the sandbox, with no model" } ?? "Set a check command first")
        }
    }

    static func result(_ t: ProjectTests) -> String {
        let word: String =
            switch t.result.end {
            case .passed: "Passed"
            case .failed: "Failed"
            case .timeout: "Took too long"
            case .notRun: "Couldn't run"
            case .stopped: "Stopped"
            }
        return t.result.stale ? "\(word), out of date: files changed since" : word
    }

    static func colour(_ t: ProjectTests) -> NSColor {
        if t.result.stale { return Look.quiet }
        switch t.result.end {
        case .passed: return Look.green
        case .failed: return Look.red
        default: return Look.amber
        }
    }
}

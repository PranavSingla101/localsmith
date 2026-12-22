import AppKit
import SwiftUI

/// Mission Control's page (UI.md section 5): the heading, then Needs you, Running, Done and
/// Projects, each one rounded group with a line between its rows, empty ones hidden.
struct MissionView: View {
    @Bindable var model: AppModel
    @State private var showQuiet = false

    var body: some View {
        ScrollView {
            // Drawn again each minute, so "12 min" stays true while the page is left open.
            TimelineView(.periodic(from: .now, by: 60)) { _ in
                content.frame(maxWidth: Look.line, alignment: .leading)
                    .padding(.horizontal, 24).padding(.vertical, 36).frame(maxWidth: .infinity)
            }
        }
    }

    private var content: some View {
        VStack(alignment: .leading, spacing: 26) {
            if let f = model.mission {
                let page = AppModel.page(f)
                heading(f.heading, needs: !page.needs.isEmpty)
                if !page.needs.isEmpty { group { rows(page.needs, id: \.key) { needRow($0) } } }
                if !page.running.isEmpty {
                    section("Running") { rows(page.running, id: \.message) { runningRow($0) } }
                }
                if !page.done.isEmpty {
                    section("Done") { rows(page.done, id: \.message) { doneRow($0) } }
                }
                projectsSection(page)
            } else {
                Text("Reading…").foregroundStyle(Color(Look.quiet))
            }
        }
    }

    private func heading(_ text: String, needs: Bool) -> some View {
        HStack(spacing: 10) {
            Image(systemName: needs ? "exclamationmark.circle.fill" : "checkmark.circle.fill")
                .foregroundStyle(Color(needs ? Look.amber : Look.green)).accessibilityHidden(true)
            Text(text)
        }
        .zfont(size: 24, weight: .semibold)
    }

    // MARK: Sections

    private func section<C: View>(_ title: String, @ViewBuilder _ rows: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).zfont(size: 13, weight: .medium).foregroundStyle(Color(Look.quiet)).padding(.leading, 2)
            group(rows)
        }
    }

    private func group<C: View>(@ViewBuilder _ rows: () -> C) -> some View {
        VStack(alignment: .leading, spacing: 0) { rows() }
            .background(Color(Look.sidebar))
            .clipShape(.rect(cornerRadius: 12))
            .overlay(RoundedRectangle(cornerRadius: 12).strokeBorder(Color(Look.lines)))
    }

    /// The rows, with a thin line between them.
    private func rows<T, ID: Hashable, C: View>(
        _ all: [T], id: KeyPath<T, ID>, @ViewBuilder _ row: @escaping (T) -> C
    ) -> some View {
        ForEach(all, id: id) { one in
            if one[keyPath: id] != all.first?[keyPath: id] {
                Rectangle().fill(Color(Look.lines)).frame(height: 1).padding(.leading, 44)
            }
            row(one)
        }
    }

    @ViewBuilder private func projectsSection(_ page: AppModel.MissionPage) -> some View {
        if !page.projects.isEmpty || !page.quiet.isEmpty {
            section("Projects") {
                rows(page.projects + (showQuiet ? page.quiet : []), id: \.id) { projectRow($0) }
            }
            if !page.quiet.isEmpty {
                Button(showQuiet ? "Show fewer" : "Show \(page.quiet.count) more") { showQuiet.toggle() }
                    .buttonStyle(.plain).zfont(size: 13).foregroundStyle(Color(Look.quiet)).padding(.top, -14)
                    .padding(.leading, 2).help("Projects with no task, commit, notes change or Run tests for 14 days")
            }
        }
    }

    // MARK: Rows

    private func needRow(_ a: Attention) -> some View {
        let (symbol, colour) = a.kind == "failed" ? ("xmark", Look.red) : ("triangle.fill", Look.amber)
        var under = [projectName(a.project)]
        if a.kind == "failed" { under.append(a.source ?? "failed") }
        if a.kind == "notes" {
            under.append("your notes")
            if let d = a.date { under.append(d) }
        }
        return MissionRow(
            symbol: symbol, colour: colour, word: a.kind == "failed" ? "Failed" : "Needs you", title: a.title,
            under: under.compactMap { $0 }.joined(separator: " · "),
            help: a.source.map { a.kind == "notes" ? "From \($0)" : $0 },
            time: a.at.map { AppModel.ago($0, now: model.now()) },
            button: a.kind == "notes" ? nil : (a.kind == "approval" ? "Review" : "Open"), strong: a.kind == "approval",
            action: { model.openItem(a) },
            hide: a.kind == "notes" ? { model.hide(a) } : nil, hideHelp: "Hide until tomorrow, or until it changes")
    }

    private func runningRow(_ t: MissionTask) -> some View {
        let queued = t.state == "queued"
        let under = [projectName(t.project), queued ? "waiting its turn" : nil]
        return MissionRow(
            symbol: queued ? "circle" : "circle.fill", colour: queued ? Look.quiet : Look.blue,
            word: queued ? "Queued" : "Running", title: t.title,
            under: under.compactMap { $0 }.joined(separator: " · "),
            time: queued ? nil : AppModel.ago(t.at, now: model.now()),
            button: nil, action: { model.open(.chat(t.chat)) },
            stop: queued ? nil : { model.stop(message: t.message) },
            hide: queued ? { model.stop(message: t.message) } : nil, hideHelp: "Remove from the queue")
    }

    private func doneRow(_ t: MissionTask) -> some View {
        let under = [projectName(t.project), t.did]
        return MissionRow(
            symbol: "checkmark", colour: Look.green, word: "Done", title: t.title,
            under: under.compactMap { $0 }.joined(separator: " · "),
            time: AppModel.ago(t.at, now: model.now()), button: nil, action: { model.open(.chat(t.chat)) },
            hide: { model.clearDone(t) }, hideHelp: "Clear")
    }

    /// Nothing in it opens or moves: a click anywhere continues, and where its facts came from is
    /// under the pointer.
    private func projectRow(_ p: MissionProject) -> some View {
        let checking = model.missionChecking.contains(p.id)
        return MissionRow(
            symbol: "folder", colour: Look.quiet, word: "Project", title: p.name, under: AppModel.under(p),
            help: AppModel.tip(p, now: model.now()), warning: AppModel.warning(p, checking: checking),
            checking: checking, tests: RunTests(model: model, project: p),
            button: "Continue", action: { model.continueProject(p) })
    }

    private func projectName(_ id: UInt64?) -> String? {
        guard let id else { return nil }
        return model.mission?.projects.first { $0.id == id }?.name ?? model.projects.first { $0.project == id }?.name
    }
}

/// One two-line row: a symbol, the title and what's under it, how long ago, one button, and `×`
/// on hover in the time's place. The
/// words are a button of their own: joined with the one beside them, VoiceOver's press on a
/// project ran Continue and its details couldn't be opened (22 Dec).
struct MissionRow: View {
    let symbol: String
    let colour: NSColor
    let word: String
    let title: String
    let under: String
    var help: String? = nil
    var warning: String? = nil
    /// The warning is from before, and being read again.
    var checking = false
    var time: String? = nil
    var tests: RunTests? = nil
    let button: String?
    /// The one to press first: white, not grey.
    var strong = false
    let action: () -> Void
    var stop: (() -> Void)? = nil
    var hide: (() -> Void)? = nil
    var hideHelp = ""
    @State private var hovering = false

    var body: some View {
        HStack(spacing: 10) {
            Button(action: action) { words }.buttonStyle(.plain).help(help ?? "")
                .accessibilityActions { if let hide { Button(hideHelp, action: hide) } }
            if let hide, hovering {
                Button(action: hide) { Image(systemName: "xmark") }.buttonStyle(.plain)
                    .foregroundStyle(Color(Look.quiet)).help(hideHelp).accessibilityLabel(hideHelp)
            } else if let time {
                Text(time).zfont(size: 12).foregroundStyle(Color(Look.quiet)).monospacedDigit()
            }
            if let stop {
                Button(action: stop) { Image(systemName: "stop.fill") }.buttonStyle(.plain)
                    .help("Stop this task").accessibilityLabel("Stop")
            }
            if let tests { tests }
            if let button {
                Button(button, action: action).buttonStyle(Pill(strong: strong))
                    .accessibilityLabel("\(button): \(title)")
            }
        }
        .padding(.trailing, 14)
        .background(Color(Look.hover).opacity(hovering ? 0.5 : 0))
        .onHover { hovering = $0 }
    }

    private var words: some View {
        HStack(spacing: 12) {
            Image(systemName: symbol).zfont(size: 11, weight: .bold).foregroundStyle(Color(colour))
                .frame(width: 18).accessibilityLabel(word)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 8) {
                    Text(title).zfont(size: 14, weight: .medium).lineLimit(1)
                    if let warning {
                        Text(warning).zfont(.caption).foregroundStyle(Color(checking ? Look.quiet : Look.amber))
                    }
                }
                if !under.isEmpty {
                    Text(under).zfont(size: 12).foregroundStyle(Color(Look.quiet)).lineLimit(1)
                }
            }
            Spacer(minLength: 0)
        }
        .padding(.leading, 14).padding(.vertical, 12)
        .contentShape(.rect)  // the whole row but its buttons
    }
}

/// A button on the page: a grey pill, or white for the one that matters.
private struct Pill: ButtonStyle {
    let strong: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.zfont(size: 12, weight: .medium)
            .foregroundStyle(Color(strong ? Look.onButton : Look.text))
            .padding(.horizontal, 12).padding(.vertical, 5)
            .background(Capsule().fill(Color(strong ? Look.button : Look.hover)))
            .contentShape(.capsule).opacity(configuration.isPressed ? 0.6 : 1)
    }
}

/// A project's last Run tests and the button for it, once it has a check command.
struct RunTests: View {
    @Bindable var model: AppModel
    let project: MissionProject

    var body: some View {
        let check = model.checkCommand(project.id)
        let state = model.testing[project.id]
        if let state {
            Text(state == "running" ? "Testing…" : "Waiting to test").zfont(size: 12)
                .foregroundStyle(Color(Look.quiet))
                .help(state == "running" ? "Running \(check ?? "")" : "Waiting for a task to finish changing files")
        } else if let t = project.tests {
            Text("Tests: \(Self.result(t).lowercased())").zfont(size: 12).foregroundStyle(Color(Self.colour(t)))
                .lineLimit(1)
                .help("\(AppModel.ago(t.at, now: model.now())) · \(t.result.command)\n\(t.output.suffix(2000))")
        }
        if let check {
            Button("Run tests") { model.runTests(project.id) }.buttonStyle(Pill(strong: false))
                .disabled(state != nil).opacity(state == nil ? 1 : 0.5)
                .accessibilityLabel("Run tests: \(project.name)")
                .help("Runs \(check) in the sandbox, with no model")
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

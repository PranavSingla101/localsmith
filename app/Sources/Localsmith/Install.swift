import AppKit
import SwiftUI

/// The install card's rules (F25, UI.md section 11, GUARDRAILS section 10), apart from drawing.
/// The core builds the command and the facts; the app shows them, asks for Check, and sends
/// Run as an ordinary Allow, which the panel's rules still gate.
extension Approval {
    enum Audit: Equatable {
        case notChecked, checking
        case checked([PackageFacts])
        case failed(String)
    }

    /// One line of the audit. `warn` lines are amber; `bad`, a listed security problem, red.
    struct Line: Equatable {
        let text: String
        var warn = false
        var bad = false
    }

    /// Set only on an install card the core built.
    var install: InstallShown? { ask.kind == "install" ? ask.shows.install : nil }
    /// The command alone, for Copy.
    var command: String {
        let w = what
        return w.hasPrefix("Install with ") ? String(w.dropFirst("Install with ".count)) : w
    }
    var checked: Bool { if case .checked = audit { true } else { false } }
    var runLabel: String { checked ? "Run" : "Run without checking" }
    var checkLabel: String { checked ? "Check again" : "Check" }
    /// A listed security problem makes Run red.
    var runRed: Bool {
        guard case .checked(let facts) = audit else { return false }
        return facts.contains { !($0.problems ?? []).isEmpty }
    }
    var title: String {
        let n = install?.packages.count ?? 0
        return n == 1 ? "Install 1 package" : "Install \(n) packages"
    }

    /// The audit, as lines. Before Check: "Not checked". A fact the core didn't find is Unknown
    /// (its warning says so), never shown as safe.
    var auditLines: [Line] {
        switch audit {
        case .notChecked: return [Line(text: "Not checked", warn: true)]
        case .checking: return [Line(text: "Checking…")]
        case .failed(let why): return [Line(text: "Check failed: \(why)", warn: true)]
        case .checked(let facts):
            return facts.flatMap { Approval.lines(for: $0, named: facts.count > 1) }
        }
    }

    static func lines(for f: PackageFacts, named: Bool) -> [Line] {
        let mark = f.warnings.isEmpty ? "✓" : "·"
        let who = named ? "\(f.name)@\(f.version): " : ""
        let age = f.ageDays.map(Approval.age) ?? "Age unknown"
        var out = [Line(text: "\(mark) \(who)\(age) · \(f.licence ?? "Licence unknown")")]
        switch f.script {
        case false?: out.append(Line(text: "\(mark) No install script"))
        case true?: out.append(Line(text: "▲ Has an install script; it stays off", warn: true))
        case nil: out.append(Line(text: "Install script unknown", warn: true))
        }
        switch f.problems {
        case let p? where p.isEmpty: out.append(Line(text: "\(mark) No listed security problems"))
        case let p?: out.append(Line(text: "▲ Listed security problems: \(p.joined(separator: ", "))", bad: true))
        case nil: out.append(Line(text: "Security problems unknown", warn: true))
        }
        return out + f.warnings.map { Line(text: "▲ \($0)", warn: true) }
    }

    /// "3 days old", "5 weeks old", "7 months old", "2 years old".
    static func age(_ days: Int64) -> String {
        let (n, unit): (Int64, String) =
            switch days {
            case ..<14: (days, "day")
            case ..<60: (days / 7, "week")
            case ..<730: (days / 30, "month")
            default: (days / 365, "year")
            }
        return "\(n) \(unit)\(n == 1 ? "" : "s") old"
    }
}

extension AppModel {
    /// An install you pressed Run on is under way in this chat: the label beside the title
    /// says "Downloading packages" instead of "Private", since this one command uses the internet.
    func downloading(in chat: UInt64) -> Bool {
        guard let task = activeTask(in: chat) else { return false }
        return live[task]?.steps.contains { $0.tool == "propose_install" && $0.state == .running } ?? false
    }

    /// Check: the core reads the card's tool and packages again and fetches the four facts.
    /// Pressing it again while one is under way does nothing.
    func check(in chat: UInt64) {
        guard let card = approvals[chat], let i = card.install, card.audit != .checking else { return }
        let approval = card.ask.approval
        setAudit(.checking, approval: approval, in: chat)
        ask(
            .installCheck(tool: i.tool, packages: i.packages),
            failed: { [weak self] p in self?.setAudit(.failed(p.text), approval: approval, in: chat) },
            then: { [weak self] r in
                guard case .checked(let facts) = r else { return }
                self?.setAudit(.checked(facts), approval: approval, in: chat)
            })
    }
}

/// The install card, in the same docked panel as every approval, so the model can't imitate it.
struct InstallCard: View {
    @Bindable var model: AppModel
    let chat: UInt64
    let card: Approval
    let install: InstallShown
    let ready: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(card.title).zfont(.headline)
            HStack(alignment: .firstTextBaseline) {
                Text(card.command).zfont(.body, design: .monospaced).fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityLabel("Install command: \(card.command)")
                Button("Copy") {
                    NSPasteboard.general.clearContents()
                    NSPasteboard.general.setString(card.command, forType: .string)
                }
            }
            Grid(alignment: .leadingFirstTextBaseline, horizontalSpacing: 12, verticalSpacing: 4) {
                if let why = card.detail, Approval.lines(why) <= Approval.longLines {
                    row("Why", [Approval.Line(text: why)])
                }
                row("Audit", card.auditLines)
                row("Network", [Approval.Line(text: "Internet, for this command only")])
                row("Changes", [Approval.Line(text: install.files.joined(separator: ", "))])
            }
            .zfont(.callout)
            if let why = card.detail, Approval.lines(why) > Approval.longLines {
                // A long reason scrolls; Run wakes once it's read to the end, like any approval.
                Detail(text: why) { model.readToEnd(in: chat) }
            }
            HStack {
                Button("Deny") { model.answer(.deny, in: chat) }
                    .keyboardShortcut(.defaultAction).accessibilityHint("Denies this install")
                Button(card.checkLabel) { model.check(in: chat) }.disabled(card.audit == .checking)
                    .accessibilityHint("Looks up age, licence, known problems and install script")
                Spacer()
                Button(card.runLabel) { model.answer(.allow, in: chat) }.disabled(!ready)
                    .tint(card.runRed ? .red : nil).buttonStyle(.borderedProminent)
                    .accessibilityHint(card.runRed ? "Risky: a listed security problem" : "Runs this install")
            }
        }
    }

    private func row(_ name: String, _ lines: [Approval.Line]) -> some View {
        GridRow {
            Text(name).foregroundStyle(Color(Look.quiet))
            VStack(alignment: .leading, spacing: 2) {
                ForEach(Array(lines.enumerated()), id: \.offset) { _, l in
                    Text(l.text).foregroundStyle(l.bad ? .red : l.warn ? .orange : .primary).textSelection(.enabled)
                }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Tool folders (Settings, Safety; GUARDRAILS section 10): folders commands may read and run
/// programs from, such as Node's, which live in your home folder. The core checks each.
extension AppModel {
    var toolFolders: [String] {
        (settings["tool_folders"] ?? "").split(separator: "\n").map(String.init).filter { !$0.isEmpty }
    }

    func addToolFolder(_ path: String) {
        guard !toolFolders.contains(path) else {
            toolsProblem = "\(path) is already a tool folder."
            return
        }
        setToolFolders(toolFolders + [path])
    }

    func removeToolFolder(_ path: String) {
        setToolFolders(toolFolders.filter { $0 != path })
    }

    private func setToolFolders(_ list: [String]) {
        toolsProblem = nil
        ask(
            .settingsSet(key: "tool_folders", value: list.joined(separator: "\n")),
            failed: { [weak self] p in self?.toolsProblem = p.text },
            then: { [weak self] _ in self?.loadModels() })
    }
}

struct ToolFolders: View {
    @Bindable var model: AppModel

    var body: some View {
        Section("Tool folders") {
            Text(
                "Commands may read and run programs from these folders, such as Node's. At most four; never your home folder or Documents."
            )
            .zfont(.callout).foregroundStyle(Color(Look.quiet))
            if model.toolFolders.isEmpty { Text("None added.").foregroundStyle(Color(Look.quiet)) }
            ForEach(model.toolFolders, id: \.self) { f in
                HStack {
                    Text(f).zfont(.body, design: .monospaced).textSelection(.enabled)
                    Spacer()
                    Button("Remove") { model.removeToolFolder(f) }.accessibilityLabel("Remove \(f)")
                }
            }
            if let node = NodeSetup().toAdd(model.toolFolders) {
                HStack {
                    Text("Found Node \(node.version) at \(node.path)").textSelection(.enabled)
                    Spacer()
                    Button("Add") { model.addToolFolder(node.path) }.disabled(model.toolFolders.count >= 4)
                        .accessibilityLabel("Add Node \(node.version)")
                }
            }
            Button("Add Folder…", action: choose).disabled(model.toolFolders.count >= 4)
            if let why = model.toolsProblem {
                Text(why).foregroundStyle(Color(Look.red)).textSelection(.enabled)
            }
        }
    }

    private func choose() {
        let panel = NSOpenPanel()
        (panel.canChooseDirectories, panel.canChooseFiles, panel.showsHiddenFiles) = (true, false, true)
        panel.message = "Choose a folder that holds a tool, such as ~/.nvm/versions/node/v22.0.0"
        if panel.runModal() == .OK, let url = panel.url { model.addToolFolder(url.path) }
    }
}

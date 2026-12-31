import AppKit
import SwiftUI

/// The main window (UI.md section 2): sidebar, then the chat or New. Panels come later.
struct MainView: View {
    @Bindable var model: AppModel

    var body: some View {
        NavigationSplitView(columnVisibility: columns) {
            Sidebar(model: model).navigationSplitViewColumnWidth(min: 200, ideal: 240, max: 320)
        } detail: {
            VStack(spacing: 0) {
                Rule()  // under the title bar; the panel's edge meets it
                if let p = model.problem { problemBar(p) }
                switch model.screen {
                case .new: NewChat(model: model)
                case .chat(let id): ChatScreen(model: model, chat: id)
                case .mission: MissionView(model: model)
                }
            }
            // The split view asks how tall this must be at almost no width, where a notice's text
            // wraps to thousands of points, and then outgrew the window. No height is needed.
            .frame(minHeight: 0, maxHeight: .infinity, alignment: .top)
            .background(Color(Look.background))
            .navigationTitle(MainView.title(of: model.screen, chats: model.chats))
        }
        .alert("Use the updated engine?", isPresented: $model.confirmingEngine) {
            Button("Update") { model.updateEngine() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(model.engineUpdateText)
        }
        .zfont(.body)  // text with no style of its own
        .environment(\.zoom, model.zoom)
        .frame(minWidth: 900, minHeight: 600)
    }

    /// The one title bar's text (UI.md section 2): the chat's title, not the app's name.
    nonisolated static func title(of screen: AppModel.Screen, chats: [ChatSummary]) -> String {
        switch screen {
        case .new: "New chat"
        case .mission: "Mission Control"
        case .chat(let id): chats.first { $0.chat == id }?.title ?? ""
        }
    }

    private var columns: Binding<NavigationSplitViewVisibility> {
        Binding(get: { model.sidebarShown ? .all : .detailOnly }, set: { model.sidebarShown = $0 != .detailOnly })
    }

    private func problemBar(_ p: String) -> some View {
        HStack {
            if p == AppModel.engineNotice {
                Image(systemName: "arrow.down.circle").foregroundStyle(Color(Look.blue))
            } else {
                Image(systemName: "xmark.octagon").foregroundStyle(Color(Look.red))
            }
            Text(p).textSelection(.enabled)
            Spacer()
            if let fix = model.problemAction() {
                Button(fix) { model.fixProblem() }.buttonStyle(.plain).foregroundStyle(Color.accentColor)
            }
            Button(p == AppModel.engineNotice ? "Not now" : "Dismiss") { model.dismissProblem() }.buttonStyle(.plain)
                .foregroundStyle(Color(Look.quiet))
        }
        .padding(10).background(Color(Look.card))
    }
}

struct Sidebar: View {
    @Bindable var model: AppModel
    @State private var deleting: ChatSummary?
    @State private var removing: ProjectInfo?
    @State private var envAsk: EnvAsk?
    @State private var renaming: ProjectInfo?
    @State private var checking: ProjectInfo?
    @State private var newCheck = ""
    @State private var newName = ""
    /// Where each project's row and the list's own corner are in the window, to know which project a
    /// chat is dropped on: a drop is measured from the corner, below the title bar.
    @State private var places: [UInt64: CGRect] = [:]
    @State private var corner = CGPoint.zero

    var body: some View {
        List(selection: selected) {
            // The sidebar list sets its own row font, so each row is zoomed here.
            Label("New", systemImage: "plus").zfont(.body, zoom: model.zoom).picks(.new, model)
            HStack {
                Label("Mission Control", systemImage: "square.grid.2x2")
                Spacer()
                if model.needsYou > 0 {  // the number that need you (UI.md section 3)
                    Text("\(model.needsYou)").zfont(.caption, weight: .bold).foregroundStyle(Color(Look.onButton))
                        .padding(.horizontal, 6).background(Capsule().fill(Color(Look.amber)))
                        .accessibilityLabel("\(model.needsYou) need you")
                }
            }
            .zfont(.body, zoom: model.zoom)
            .picks(.mission, model)
            // Headers are rows: macOS draws a Section header in its own fixed font, so it can't zoom.
            Section {
                heading("Projects") {
                    Button {
                        if let path = chooseFolder() { model.lookAt(path) }
                    } label: {
                        Image(systemName: "plus").frame(width: 24, height: 20).contentShape(.rect)
                    }
                    .buttonStyle(.plain).help("Add a project folder").accessibilityLabel("Add a project")
                }
                ForEach(model.projects, id: \.project) { p in
                    projectRow(p)
                    if model.openProjects.contains(p.project) {
                        ForEach(model.chats(in: p.project), id: \.chat) { chatRow($0).padding(.leading, 18) }
                    }
                }
            }
            Section {
                heading("Recents") { EmptyView() }
                ForEach(model.chats(in: nil), id: \.chat) { chatRow($0) }
            }
        }
        // A click here keeps the keyboard here, so the picked row stays highlighted; typing a
        // letter moves it to the message box with that letter, as in Mail's search.
        .onKeyPress(phases: .down) { press in
            guard press.modifiers.isDisjoint(with: [.command, .control, .option]) else { return .ignored }
            return model.typeIntoBox(press.characters) ? .handled : .ignored
        }
        // The list takes every drop: a row with a drop of its own keeps folders from the list, or
        // the list from its empty space (tried with Finder, 31 Dec).
        .dropDestination(for: SidebarDrop.self) { items, at in
            let at = CGPoint(x: at.x + corner.x, y: at.y + corner.y)
            return model.drop(items, on: model.projects.first { places[$0.project]?.contains(at) == true })
        }
        .onGeometryChange(for: CGPoint.self) {
            $0.frame(in: .global).origin
        } action: {
            corner = $0
        }
        .scrollContentBackground(.hidden)
        .background(Color(Look.sidebar))
        .safeAreaInset(edge: .bottom) { RamCard(model: model).padding(10) }
        .confirmationDialog(
            "Delete \(deleting?.title ?? "")?",
            isPresented: .init(get: { deleting != nil }, set: { if !$0 { deleting = nil } })
        ) {
            Button("Delete", role: .destructive) { if let c = deleting { model.deleteChat(c.chat) } }
        } message: {
            Text("The chat and all its messages are deleted, and can't be brought back.")
        }
        .confirmationDialog(
            "Remove \(removing?.name ?? "")?",
            isPresented: .init(get: { removing != nil }, set: { if !$0 { removing = nil } })
        ) {
            Button("Remove from Localsmith", role: .destructive) {
                if let p = removing { model.removeProject(p.project) }
            }
        } message: {
            Text(removing.map { model.removeWarning($0.project) } ?? "")
        }
        .alert("Rename project", isPresented: .init(get: { renaming != nil }, set: { if !$0 { renaming = nil } })) {
            TextField("Name", text: $newName)
            Button("Rename") { if let p = renaming { model.renameProject(p.project, to: newName) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Check command", isPresented: .init(get: { checking != nil }, set: { if !$0 { checking = nil } })) {
            TextField("make test", text: $newCheck)
            Button("Save") { if let p = checking { model.setCheck(p.project, to: newCheck) } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text(
                "Runs in the sandbox after the agent changes files; failures go back to it, up to 3 tries. Leave it empty for none."
            )
        }
        .sheet(item: $envAsk) { e in EnvSheet(model: model, asking: e) { envAsk = nil } }
        .sheet(item: $model.adding) { a in AddingSheet(model: model, adding: a) }
        .sheet(item: $model.undoing) { u in UndoSheet(model: model, undoing: u) }
    }

    /// A section's heading, drawn as a row that can't be selected.
    private func heading(_ title: String, @ViewBuilder trailing: () -> some View) -> some View {
        HStack {
            Text(title).foregroundStyle(Color(Look.quiet))
            Spacer()
            trailing()
        }
        .zfont(.subheadline, zoom: model.zoom, weight: .semibold)
        .padding(.top, 8)
        .selectionDisabled()
        .accessibilityAddTraits(.isHeader)
    }

    private func chatRow(_ c: ChatSummary) -> some View {
        HStack {
            Text(c.title).lineLimit(1)
            Spacer()
            Mark(state: model.mark(c))
        }
        .zfont(.body, zoom: model.zoom)
        .picks(.chat(c.chat), model)
        .draggable(AppModel.dragged(c))  // a Recents chat drags into a project (UI.md section 3)
        .contextMenu {
            if c.project == nil, !model.projects.isEmpty {
                Menu("Move to Project") {
                    ForEach(model.projects, id: \.project) { p in
                        Button(p.name) { model.moveChat(c.chat, to: p.project) }
                    }
                }
            }
            Button("Export…") { export(c) }
            Button("Delete…", role: .destructive) { deleting = c }
        }
    }

    /// The `⋯` menu beside a project (UI.md section 3), here as its right-click menu.
    @ViewBuilder private func projectMenu(_ p: ProjectInfo) -> some View {
        Button("New Chat") { model.newChat(in: p.project) }.disabled(p.missing)
        Button("Show in Finder") { NSWorkspace.shared.selectFile(nil, inFileViewerRootedAtPath: p.path) }
            .disabled(p.missing)
        Button("Rename…") { (newName, renaming) = (p.name, p) }
        if p.missing {
            Button("Choose Folder Again…") { if let path = chooseFolder() { model.lookAt(path, again: p.project) } }
        }
        Divider()
        switch p.notes {
        case .absent: Text("No project notes (AGENTS.md or CLAUDE.md)")
        case .on: Button("Stop Using Project Notes") { model.setNotes(p.project, use: false) }
        case .off: Button("Use Project Notes…") { model.reviewNotes(p.project) }.disabled(p.missing)
        case .changed: Button("Project Notes Changed: Review…") { model.reviewNotes(p.project) }.disabled(p.missing)
        }
        Divider()
        Button(p.check.map { "Check Command: \($0)…" } ?? "Set Check Command…") {
            (newCheck, checking) = (p.check ?? "", p)
        }
        Toggle(
            "Commands May Read .env",
            isOn: .init(
                get: { p.env },
                set: { on in
                    if on {
                        envAsk = EnvAsk(p, left: false)
                    } else {
                        model.setEnv(p.project, on: false) { envAsk = EnvAsk(p, left: true) }
                    }
                })
        )
        .disabled(p.missing)
        if p.envLeft {
            Button("Copies of .env May Remain…") { envAsk = EnvAsk(p, left: true) }.disabled(p.missing)
        }
        Divider()
        Button("Remove from Localsmith…", role: .destructive) { removing = p }
    }

    /// Saves the chat as Markdown where you choose.
    private func export(_ c: ChatSummary) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = c.title.replacingOccurrences(of: "/", with: "-") + ".md"
        panel.allowedContentTypes = [.init(filenameExtension: "md")!]
        if panel.runModal() == .OK, let url = panel.url { model.export(c.chat, to: url.path) }
    }

    /// A project and its own arrow; a click anywhere on it opens or closes it. macOS's outline
    /// arrows (DisclosureGroup) opened the wrong project, or none, when clicked (19 Dec).
    private func projectRow(_ p: ProjectInfo) -> some View {
        let open = model.openProjects.contains(p.project)
        return Button {
            model.setOpen(p.project, !open)
        } label: {
            HStack(spacing: 4) {
                Image(systemName: "chevron.right").zfont(.caption, zoom: model.zoom, weight: .semibold)
                    .foregroundStyle(Color(Look.quiet)).rotationEffect(.degrees(open ? 90 : 0)).frame(width: 14)
                ProjectLabel(project: p)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .zfont(.body, zoom: model.zoom)
        .listRowBackground(RowBack())
        .selectionDisabled()
        .accessibilityLabel("\(p.name), \(open ? "open" : "closed")\(p.env ? ", commands may read .env files" : "")")
        .accessibilityHint(open ? "Hides its chats" : "Shows its chats")
        .contextMenu { projectMenu(p) }
        .onGeometryChange(for: CGRect.self) {
            $0.frame(in: .global)
        } action: {
            places[p.project] = $0
        }
        .onDisappear { places[p.project] = nil }  // scrolled away
    }

    private var selected: Binding<AppModel.Screen?> {
        Binding(get: { model.screen }, set: { if let s = $0, s != model.screen { model.open(s, fromSidebar: true) } })
    }
}

private struct NewChat: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Spacer()
            Text("What would you like to do?").zfont(.title2)
            MessageBox(model: model, prompt: "Describe a task or ask a question", stop: nil)
            HStack(spacing: 14) {
                PlaceChip(model: model, chat: nil)
                ProjectMenu(model: model)
                ModeMenu(model: model)
                ModelMenu(model: model)
            }
            .overlay(alignment: .topLeading) {  // below the row, without moving the centred box
                VStack {
                    FitNote(model: model)
                    RoomNote(model: model)
                }
                .padding(.top, 28)
            }
            Spacer()
        }
        .frame(maxWidth: Look.column).padding(24).frame(maxWidth: .infinity)
    }
}

private struct ChatScreen: View {
    @Bindable var model: AppModel
    let chat: UInt64
    /// A Node to add for this chat's project, looked for when the chat opens or settings change.
    @State private var node: NodeSetup.Found?

    private var names: [String: String] {
        Dictionary(model.models.map { ($0.model, $0.name) }, uniquingKeysWith: { a, _ in a })
    }

    var body: some View {
        let files = model.filesOpen.contains(chat) ? model.filesProject(chat) : nil
        let wide = files.map { (model.browsers[$0.project]?.full ?? false) && model.approvals[chat] == nil } ?? false
        HStack(spacing: 0) {
            if !wide { conversation }
            if let files {
                FilesPanel(model: model, chat: chat, project: files)
            } else if model.tasksOpen.contains(chat) {
                TasksPanel(tasks: model.tasks[chat] ?? [])
            }
        }
        .toolbar { ToolbarItemGroup(placement: .primaryAction) { panelButtons } }
    }

    /// Tasks and Files, in the title bar beside the chat's title.
    @ViewBuilder private var panelButtons: some View {
        Button {
            model.toggleTasks(in: chat)
        } label: {
            Image(systemName: "checklist")
        }
        .foregroundStyle(Color(model.tasksOpen.contains(chat) ? Look.text : Look.quiet))
        .help("Tasks").accessibilityLabel("Tasks panel")
        if model.filesProject(chat) != nil {  // not shown for Recents
            Button {
                model.toggleFiles(in: chat)
            } label: {
                Image(systemName: "folder")
            }
            .foregroundStyle(Color(model.filesOpen.contains(chat) ? Look.text : Look.quiet))
            .help("Files").accessibilityLabel("Files panel")
        }
    }

    private var conversation: some View {
        let summary = model.chats.first { $0.chat == chat }
        return VStack(spacing: 0) {
            ChatList(
                chat: chat,
                rows: ChatRow.build(
                    model.messages[chat] ?? [], live: model.live, names: names, steers: model.steers[chat] ?? [],
                    fitsNow: model.loadState() == .loaded || model.room?.fit.fits == true),
                panel: model.filesOpen.contains(chat)
                    ? FilesPanel.usual + 1 : model.tasksOpen.contains(chat) ? TasksPanel.usual + 1 : 0,
                resume: { model.resume(chat) },
                editSteer: { model.editSteer($0, in: chat) }, deleteSteer: { model.deleteSteer($0, in: chat) },
                undo: summary?.project == nil ? nil : { model.previewUndo(chat: chat, message: $0) },
                openPage: { model.openPage($0, in: model.filesProject(chat)) },
                fix: { model.fixFailure($0, in: chat) })
            VStack(spacing: 6) {
                if let card = model.approvals[chat] {
                    ApprovalPanel(model: model, chat: chat, card: card)
                }
                if let node, !model.nodeDeclined { NodeOffer(model: model, found: node) }
                TestsNote(model: model, chat: chat)
                SummaryOffer(model: model, chat: chat)
                BrowserNotes(model: model, chat: chat)
                RoomNote(model: model)
                MessageBox(model: model, prompt: "Reply", stop: model.activeTask(in: chat))
                HStack(spacing: 14) {
                    PlaceChip(model: model, chat: chat)
                    ModeMenu(model: model)
                    ModelMenu(model: model)
                }
                FitNote(model: model)
            }
            .frame(maxWidth: Look.column).padding(16).frame(maxWidth: .infinity)
        }
        .onChange(
            of: [String(chat), model.settings["tool_folders"] ?? "-", String(model.projects.count)], initial: true
        ) {
            node = model.nodeOffer(in: chat)
        }
    }
}

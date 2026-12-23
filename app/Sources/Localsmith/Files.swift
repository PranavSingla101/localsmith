import AppKit
import SwiftUI

/// The Files panel's state for one project (UI.md section 13, F17): read-only. Folders load as
/// you open them; one file at a time, up to 2 MB; secrets never preview.
struct Browser: Equatable {
    struct Tab: Equatable {
        let path: String
        /// A temporary tab (slanted name) is replaced by the next file; double-click keeps it.
        var kept: Bool
    }

    var tabs: [Tab] = []
    var current: String?
    /// Each opened folder's names, by its path ("." is the top), and the folders shown open.
    var folders: [String: [Entry]] = [:]
    var expanded: Set<String> = []
    /// Each file's text, or why it isn't shown.
    var shown: [String: Result<String, Problem>] = [:]
    /// The last file shown. It stays until the next one's text is here, so nothing flickers.
    var last: String?
    /// The file whose text is on screen: the current one, or the last while that loads.
    var visible: String? {
        guard let current else { return nil }
        return shown[current] == nil && last.map({ shown[$0] != nil }) == true ? last : current
    }
    var filter = ""
    var found: [Found] = []
    var full = false
    var treeHidden = false
    var wrap = true
    var formatted = true

    /// One click opens a temporary tab, replacing the last temporary one; `keep` keeps it.
    mutating func open(_ path: String, keep: Bool = false) {
        if let i = tabs.firstIndex(where: { $0.path == path }) {
            if keep { tabs[i].kept = true }
        } else if let i = tabs.firstIndex(where: { !$0.kept }) {
            tabs[i] = Tab(path: path, kept: keep)
        } else {
            tabs.append(Tab(path: path, kept: keep))
        }
        if let current, shown[current] != nil { last = current }
        current = path
    }

    mutating func close(_ path: String) {
        guard let i = tabs.firstIndex(where: { $0.path == path }) else { return }
        tabs.remove(at: i)
        if current == path { current = tabs.isEmpty ? nil : tabs[min(i, tabs.count - 1)].path }
    }

    mutating func closeOthers() {
        tabs.removeAll { $0.path != current }
    }

    mutating func collapseAll() { expanded = [] }

    /// The rows of the tree as shown: each name with its depth, open folders' names under them.
    func rows(in folder: String = ".", depth: Int = 0) -> [(path: String, entry: Entry, depth: Int)] {
        (folders[folder] ?? []).flatMap { e -> [(path: String, entry: Entry, depth: Int)] in
            let path = folder == "." ? e.name : "\(folder)/\(e.name)"
            let row = (path: path, entry: e, depth: depth)
            return e.folder && expanded.contains(path) ? [row] + rows(in: path, depth: depth + 1) : [row]
        }
    }

    /// "src / cart.py": the path shown above a file.
    static func crumbs(_ path: String) -> String { path.split(separator: "/").joined(separator: " / ") }

    static func isMarkdown(_ path: String) -> Bool {
        ["md", "markdown"].contains((path as NSString).pathExtension.lowercased())
    }
}

extension AppModel {
    /// The open chat's project, if the Files panel can show it: not in Recents, not missing.
    func filesProject(_ chat: UInt64) -> ProjectInfo? {
        let id = chats.first { $0.chat == chat }?.project
        return projects.first { $0.project == id && !$0.missing }
    }

    /// The symbol beside the title. One panel at a time: opening Files closes Tasks.
    func toggleFiles(in chat: UInt64) {
        if filesOpen.remove(chat) != nil { return }
        guard let p = filesProject(chat) else { return }
        filesOpen.insert(chat)
        if tasksOpen.remove(chat) != nil { tasksClosed.insert(chat) }
        load(".", in: p, chat: chat)  // refreshed each time it opens: there's no watcher
        for folder in browsers[p.project]?.expanded ?? [] { load(folder, in: p, chat: chat) }
    }

    func load(_ folder: String, in p: ProjectInfo, chat: UInt64) {
        let show: @MainActor (Reply) -> Void = { [weak self] r in
            guard case .listed(let entries, _) = r else { return }
            self?.browsers[p.project, default: Browser()].folders[folder] = entries
        }
        ask(.filesList(project: p.project, path: folder, chat: chat), failed: { _ in }, then: show)
    }

    /// A folder clicked: opened (and loaded) or closed.
    func toggleFolder(_ path: String, in p: ProjectInfo, chat: UInt64) {
        if browsers[p.project, default: Browser()].expanded.remove(path) == nil {
            browsers[p.project, default: Browser()].expanded.insert(path)
            load(path, in: p, chat: chat)  // after: its answer may come at once
        }
    }

    /// A file clicked: a temporary tab, or kept with a double-click. Secrets never preview.
    func openFile(_ path: String, in p: ProjectInfo, keep: Bool = false) {
        browsers[p.project, default: Browser()].open(path, keep: keep)
        let refused: @MainActor (Problem) -> Void = { [weak self] problem in
            self?.browsers[p.project]?.shown[path] = .failure(problem)
        }
        let show: @MainActor (Reply) -> Void = { [weak self] r in
            guard case .opened(let content, _) = r else { return }
            self?.browsers[p.project]?.shown[path] = .success(content)
        }
        ask(.filesRead(project: p.project, path: path), failed: refused, then: show)
    }

    /// The filter matches names only, through the same search as `@`.
    func filterFiles(_ text: String, in p: ProjectInfo) {
        browsers[p.project, default: Browser()].filter = text
        guard !text.isEmpty else {
            browsers[p.project]?.found = []
            return
        }
        let show: @MainActor (Reply) -> Void = { [weak self] r in
            guard case .found(let list) = r, self?.browsers[p.project]?.filter == text else { return }
            self?.browsers[p.project]?.found = list
        }
        ask(.filesFind(project: p.project, text: text), failed: { _ in }, then: show)
    }

    /// `⋯` → Add to chat: attached to this chat's next message, as `@` does.
    func addToChat(_ path: String, chat: UInt64) {
        var list = attached[.chat(chat)] ?? []
        if !list.contains(where: { $0.path == path }), list.count < 20 { list.append(Attach(path: path)) }
        attached[.chat(chat)] = list
    }
}

/// The panel: tabs, the file's path and buttons, the tree with its filter, and the text.
struct FilesPanel: View {
    @Bindable var model: AppModel
    let chat: UInt64
    let project: ProjectInfo
    static let usual: CGFloat = 500
    @State private var width = usual
    @State private var treeWidth: CGFloat = 190
    @Environment(\.zoom) private var zoom
    /// The height of the filter and of the bar over the text, so the line under them is one line.
    private static let bar: CGFloat = 32

    private var b: Browser { model.browsers[project.project] ?? Browser() }
    /// Full width, unless something needs your approval: then it returns to the side.
    private var wide: Bool { b.full && model.approvals[chat] == nil }

    var body: some View {
        HStack(spacing: 0) {
            edge($width, range: 320...1200, reset: Self.usual, flip: true)
            VStack(spacing: 0) {
                header
                Rule()
                HStack(spacing: 0) {
                    if !b.treeHidden || b.current == nil {
                        tree.frame(width: b.current == nil ? nil : treeWidth)
                        if b.current != nil { edge($treeWidth, range: 140...400, reset: 190, flip: false) }
                    }
                    if let path = b.visible { viewer(path) }
                }
            }
            .frame(width: wide ? nil : width)
        }
        .background(Color(Look.background).brightness(-0.04))
        .accessibilityElement(children: .contain).accessibilityLabel("Files, read-only")
    }

    // MARK: Header

    private var header: some View {
        HStack(spacing: 10) {
            if b.tabs.isEmpty {
                Text(project.name).zfont(.headline)
            } else {
                ScrollView(.horizontal, showsIndicators: false) {
                    HStack(spacing: 4) { ForEach(b.tabs, id: \.path) { tab($0) } }
                }
            }
            Spacer()
            icon(b.full ? "arrow.down.right.and.arrow.up.left" : "arrow.up.left.and.arrow.down.right", "Full width") {
                model.browsers[project.project, default: Browser()].full.toggle()
            }
            icon("xmark", "Close") { model.toggleFiles(in: chat) }
        }
        .padding(.horizontal, 12).padding(.vertical, 10)
    }

    private func tab(_ t: Browser.Tab) -> some View {
        let name = (t.path as NSString).lastPathComponent
        return HStack(spacing: 4) {
            Text(name).italic(!t.kept).lineLimit(1)
            Button {
                model.browsers[project.project]?.close(t.path)
            } label: {
                Image(systemName: "xmark").zfont(size: 9)
            }
            .buttonStyle(.plain).accessibilityLabel("Close \(name)")
        }
        .padding(.horizontal, 8).padding(.vertical, 4)
        .background(Color(b.current == t.path ? Look.hover : Look.background), in: .rect(cornerRadius: 6))
        .onTapGesture {
            // One tap for both: a second kind would make the first wait.
            if (NSApp?.currentEvent.map(Press.clicks) ?? 1) == 2 {
                model.openFile(t.path, in: project, keep: true)
            } else {
                model.browsers[project.project]?.current = t.path
            }
        }
        .help(t.path)
    }

    // MARK: Tree

    private var tree: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Image(systemName: "magnifyingglass").foregroundStyle(Color(Look.quiet))
                TextField(
                    "Filter files",
                    text: Binding(get: { b.filter }, set: { model.filterFiles($0, in: project) })
                )
                .textFieldStyle(.plain)
                if !b.expanded.isEmpty {
                    icon("arrow.down.right.and.arrow.up.left", "Collapse all folders") {
                        model.browsers[project.project]?.collapseAll()
                    }
                }
            }
            .zfont(size: 12).padding(.horizontal, 12).frame(height: Self.bar * zoom)
            Rule()
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0) {
                    if b.filter.isEmpty {
                        ForEach(b.rows(), id: \.path) { r in node(r.path, r.entry, depth: r.depth) }
                    } else {
                        ForEach(b.found, id: \.path) { f in
                            node(
                                f.path, Entry(name: f.path, folder: f.folder, secret: f.secret, ignored: false),
                                depth: 0)
                        }
                    }
                }
                .padding(6)
            }
        }
    }

    private func node(_ path: String, _ e: Entry, depth: Int) -> some View {
        let open = b.expanded.contains(path)
        return HStack(spacing: 5) {
            Image(systemName: e.folder ? (open ? "chevron.down" : "chevron.right") : "doc.text")
                .zfont(size: 10).frame(width: 12).foregroundStyle(symbol(e))
            Text(e.name).lineLimit(1).truncationMode(.middle).foregroundStyle(Color(e.ignored ? Look.quiet : Look.text))
            Spacer()
            if e.secret { Image(systemName: "lock").zfont(size: 9).foregroundStyle(Color(Look.quiet)) }
            if let c = e.change {
                Text(c == "created" ? "A" : "M").zfont(size: 10, weight: .bold)
                    .foregroundStyle(Color(c == "created" ? Look.green : Look.amber))
            }
        }
        .zfont(size: 12).padding(.leading, CGFloat(depth) * 12 + 8).padding(.trailing, 8)
        .padding(.vertical, 4)
        .modifier(
            Press(picked: b.current == path) { clicks in
                if e.folder {
                    model.toggleFolder(path, in: project, chat: chat)
                } else {
                    model.openFile(path, in: project, keep: clicks == 2)
                }
            }
        )
        .help(path)
        .contextMenu { if !e.folder { fileMenu(path) } }
        .accessibilityLabel(
            "\(e.folder ? "Folder" : "File") \(path)\(e.change.map { ", \($0)" } ?? "")\(e.secret ? ", secret" : "")")
    }

    private func symbol(_ e: Entry) -> Color {
        if e.folder { return Color(Look.quiet) }
        if e.secret { return Color(Look.red) }
        return Color(Browser.isMarkdown(e.name) ? Look.blue : Look.quiet)
    }

    // MARK: Viewer

    private func viewer(_ path: String) -> some View {
        VStack(spacing: 0) {
            // The button gives up its words before the path is cut short ("…ml", 23 Dec).
            ViewThatFits(in: .horizontal) {
                bar(path, roomy: true)
                bar(path, roomy: false)
            }
            .frame(height: Self.bar * zoom)
            Rule()
            text(path)
        }
    }

    private func bar(_ path: String, roomy: Bool) -> some View {
        HStack(spacing: 12) {
            icon("sidebar.left", b.treeHidden ? "Show the tree" : "Hide the tree") {
                model.browsers[project.project]?.treeHidden.toggle()
            }
            Text(Browser.crumbs(path)).zfont(size: 12).foregroundStyle(Color(Look.quiet)).lineLimit(1)
                .truncationMode(.middle).fixedSize(horizontal: roomy, vertical: false).help(path)
            Spacer(minLength: 0)
            if PageOpener.isPage(path) {
                if roomy {
                    OpenPageButton { model.openPage(path, in: project) }
                } else {
                    icon("arrow.up.right.square", PageOpener.title) { model.openPage(path, in: project) }
                }
            }
            if Browser.isMarkdown(path) {
                icon(b.formatted ? "chevron.left.forwardslash.chevron.right" : "doc.richtext", "Source or formatted") {
                    model.browsers[project.project]?.formatted.toggle()
                }
            }
            Menu {
                fileMenu(path)
                Toggle("Wrap Lines", isOn: binding(\.wrap))
                Button("Close Other Tabs") { model.browsers[project.project]?.closeOthers() }
                    .keyboardShortcut("t", modifiers: [])
            } label: {
                Image(systemName: "ellipsis")
            }
            .menuStyle(.borderlessButton).menuIndicator(.hidden).fixedSize().accessibilityLabel("More")
        }
        .padding(.horizontal, 12)
    }

    @ViewBuilder private func text(_ path: String) -> some View {
        switch b.shown[path] {
        case .none: ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
        case .failure(let p):
            Text(p.text).foregroundStyle(Color(Look.quiet)).padding().frame(maxWidth: .infinity, maxHeight: .infinity)
        case .success(let content) where Browser.isMarkdown(path) && b.formatted && content.utf8.count < 200_000:
            ScrollView {
                MarkdownText(text: content, size: 13).padding(16).frame(maxWidth: .infinity, alignment: .leading)
            }
        case .success(let content):
            CodeView(content: content, path: path, wrap: b.wrap)
        }
    }

    // MARK: Pieces

    @ViewBuilder private func fileMenu(_ path: String) -> some View {
        let url = URL(fileURLWithPath: project.path).appendingPathComponent(path)
        Button("Add to Chat") { model.addToChat(path, chat: chat) }.keyboardShortcut("a", modifiers: [])
        Button("Copy Path") {
            NSPasteboard.general.clearContents()
            NSPasteboard.general.setString(path, forType: .string)
        }
        .keyboardShortcut("c", modifiers: [])
        if PageOpener.isPage(path) { Button(PageOpener.title) { model.openPage(path, in: project) } }
        Button("Open in Editor") { NSWorkspace.shared.open(url) }.keyboardShortcut("o", modifiers: [])
        Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([url]) }
            .keyboardShortcut("f", modifiers: [])
    }

    private func binding(_ key: WritableKeyPath<Browser, Bool>) -> Binding<Bool> {
        Binding(
            get: { b[keyPath: key] },
            set: { model.browsers[project.project, default: Browser()][keyPath: key] = $0 })
    }

    private func icon(_ name: String, _ help: String, _ action: @escaping () -> Void) -> some View {
        Button(action: action) { Image(systemName: name) }
            .buttonStyle(.plain).foregroundStyle(Color(Look.quiet)).help(help).accessibilityLabel(help)
    }

    /// A drag edge: drag, or double-click to reset. `flip`: the edge is on the left.
    private func edge(_ size: Binding<CGFloat>, range: ClosedRange<CGFloat>, reset: CGFloat, flip: Bool) -> some View {
        let drag = DragGesture().onChanged { g in
            let moved = flip ? -g.translation.width : g.translation.width
            size.wrappedValue = min(range.upperBound, max(range.lowerBound, size.wrappedValue + moved / 8))
        }
        return Edge(drag: drag) { size.wrappedValue = reset }
    }
}

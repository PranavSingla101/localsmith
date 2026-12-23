import AppKit
import SwiftUI

/// Open in Browser (UI.md section 13): shows you a web page in the project. Only your click does
/// it; the model has no way to. The page then runs in your browser, outside the sandbox, as when
/// you double-click it in Finder.
enum PageOpener {
    static let title = "Open in Browser"

    static func isPage(_ path: String) -> Bool {
        ["html", "htm"].contains((path as NSString).pathExtension.lowercased())
    }

    /// The page's place on disk, only if it's written as inside the project. The core checks
    /// where it really leads.
    static func url(_ path: String, in p: ProjectInfo) -> URL? {
        let parts = path.split(separator: "/", omittingEmptySubsequences: false)
        guard isPage(path), !parts.contains(".."), parts.first != "" else { return nil }
        return URL(fileURLWithPath: p.path).appendingPathComponent(path)
    }

    /// The app that opens web addresses, never the one set for the file: that may be an editor.
    static var browser: URL? {
        URL(string: "https://example.com").flatMap { NSWorkspace.shared.urlForApplication(toOpen: $0) }
    }

    /// False if the Mac has no browser.
    @MainActor static func show(_ url: URL) -> Bool {
        guard let browser else { return false }
        NSWorkspace.shared.open([url], withApplicationAt: browser, configuration: NSWorkspace.OpenConfiguration())
        return true
    }

    static var help: String {
        let name = browser.map { $0.deletingPathExtension().lastPathComponent } ?? "your browser"
        return "Opens in \(name), outside the sandbox: the page can use the internet"
    }

    /// Puts each page on the last step that made or edited it, unless a later step deleted it, so
    /// a page edited five times has one button.
    static func mark(_ rows: [ChatRow]) -> [ChatRow] {
        var (seen, out): (Set<String>, [ChatRow]) = ([], rows)
        for (i, row) in rows.enumerated().reversed() {
            guard case .step(let id, let text, let problem, let tool, .done, _) = row,
                let verb = ["create_file": "Create ", "edit_file": "Edit ", "delete_file": "Delete "][tool],
                text.hasPrefix(verb)
            else { continue }
            var path = text.dropFirst(verb.count).components(separatedBy: " · ")[0]
            while path.hasPrefix("./") { path.removeFirst(2) }
            guard isPage(path), seen.insert(path).inserted, tool != "delete_file" else { continue }
            out[i] = .step(id: id, text: text, problem: problem, tool: tool, state: .done, page: path)
        }
        return out
    }
}

extension AppModel {
    /// The core opens the file first, so a secret, a link out of the project or a file that's gone
    /// is refused as in the Files panel.
    func openPage(_ path: String, in p: ProjectInfo?) {
        guard let p, let url = PageOpener.url(path, in: p) else {
            problem = "\(path) can't be opened from here"
            return
        }
        ask(.filesRead(project: p.project, path: path)) { [weak self] r in
            guard let self, case .opened = r else { return }
            if !showPage(url) { problem = "No browser was found to open \(path)" }
        }
    }
}

/// The button: small, so a step's row is no taller with it.
struct OpenPageButton: View {
    let action: () -> Void
    @State private var hovering = false

    var body: some View {
        Button(action: action) {
            HStack(spacing: 4) {
                Text(PageOpener.title)
                Image(systemName: "arrow.up.right").zfont(size: 9, weight: .semibold)
            }
            .zfont(size: 12, weight: .medium).foregroundStyle(Color(Look.text))
            .padding(.horizontal, 9).padding(.vertical, 2)
            .background(Capsule().fill(Color(hovering ? Look.hover : Look.card)))
            .contentShape(.capsule).fixedSize()
        }
        .buttonStyle(.plain).onHover { hovering = $0 }.help(PageOpener.help)
    }
}

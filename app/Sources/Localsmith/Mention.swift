import CoreTransferable
import Foundation

/// `@file` in the message box (F15): what you're typing after `@`, the lines you chose with
/// `:20-60`, and which files are big enough to ask "part or all".
enum Mention {
    /// About 4,000 tokens, at about 4 bytes a token: a bigger file asks part or all.
    static let bigBytes: UInt64 = 16_000
    /// The most text one file attached in Recents may have; a message is at most 1 MB.
    static let textBytes = 200_000

    /// The `@word` at the end of the draft, without its `@`; nil when you aren't typing one.
    static func typing(_ draft: String) -> String? {
        guard let last = draft.split(separator: /\s/, omittingEmptySubsequences: false).last,
            last.hasPrefix("@")
        else { return nil }
        return String(last.dropFirst())
    }

    /// What to search for: the name, without any `:lines`.
    static func name(_ word: String) -> String {
        word.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false).first.map(String.init) ?? ""
    }

    /// The lines in `cart.py:20-60` (or `:20`, one line); nil when none, or not lines at all.
    static func lines(_ word: String) -> (from: UInt32, to: UInt32)? {
        guard let colon = word.lastIndex(of: ":") else { return nil }
        let parts = word[word.index(after: colon)...].split(separator: "-", omittingEmptySubsequences: false)
        guard (1...2).contains(parts.count), let from = UInt32(parts[0]), from > 0 else { return nil }
        let to = parts.count == 2 ? UInt32(parts[1]) : from
        guard let to, to >= from else { return nil }
        return (from, to)
    }

    /// A file over about 4,000 tokens, attached whole: you choose part or all first.
    static func big(_ f: Found, word: String) -> Bool {
        !f.folder && f.size > bigBytes && lines(word) == nil
    }

    /// The draft with the `@word` you were typing replaced by `@path`, and a space to go on.
    static func replace(_ draft: String, with path: String) -> String {
        guard let at = draft.lastIndex(of: "@") else { return draft }
        return String(draft[..<at]) + "@" + path + " "
    }

    /// A dropped file's path in the project, or nil when it's outside it.
    static func inside(_ url: URL, root: String) -> String? {
        let base = URL(fileURLWithPath: root).standardizedFileURL.path
        let path = url.standardizedFileURL.path
        guard path.hasPrefix(base + "/") else { return nil }
        return String(path.dropFirst(base.count + 1))
    }

    /// An ordinary folder, not a file that macOS keeps as one, such as an app or a Pages document.
    static func isFolder(_ url: URL) -> Bool {
        let v = try? url.resourceValues(forKeys: [.isDirectoryKey, .isPackageKey])
        return v?.isDirectory == true && v?.isPackage != true
    }
}

/// What the sidebar takes: a folder from Finder, or a Recents chat's id as text.
enum SidebarDrop: Transferable, Equatable {
    case url(URL)
    case text(String)

    static var transferRepresentation: some TransferRepresentation {
        ProxyRepresentation(importing: { (url: URL) in SidebarDrop.url(url) })  // Finder adds the name as text too
        ProxyRepresentation(importing: { (text: String) in SidebarDrop.text(text) })
    }
}

extension AppModel {
    /// The project of the screen you're on: New's chosen one, or the chat's. Nil in Recents,
    /// where nothing can be attached.
    var hereProject: ProjectInfo? {
        let id: UInt64? =
            switch screen {
            case .chat(let chat): chats.first { $0.chat == chat }?.project
            default: newProject
            }
        return projects.first { $0.project == id }
    }

    /// The draft changed: while you type `@name`, the picker asks the core for matches.
    func typed(_ draft: String) {
        guard let word = Mention.typing(draft), let p = hereProject else {
            (found, choosing) = ([], nil)
            return
        }
        let name = Mention.name(word)
        let show: @MainActor (Reply) -> Void = { [weak self] r in
            guard let self, case .found(let list) = r, Mention.typing(self.drafts[self.screen] ?? "") == word
            else { return }
            self.found = list
        }
        ask(.filesFind(project: p.project, text: name), failed: { _ in }, then: show)
    }

    /// A pick in the `@` picker. A big file attached whole waits for `all`: true attaches it,
    /// false leaves `@path:` in the box for you to type the lines.
    func pick(_ f: Found, all: Bool? = nil) {
        let draft = drafts[screen] ?? ""
        let word = Mention.typing(draft) ?? ""
        if Mention.big(f, word: word), all == nil {
            choosing = f
            return
        }
        (found, choosing) = ([], nil)
        if all == false {
            drafts[screen] = Mention.replace(draft, with: f.path).dropLast() + ":"
            return
        }
        let lines = Mention.lines(word)
        attach(Attach(path: f.path, from: lines?.from, to: lines?.to))
        drafts[screen] = Mention.replace(draft, with: f.path)
    }

    /// Files dropped on the box: those inside this chat's project are attached; false if none were.
    /// In Recents, each file's text is read and sent with the message, as from the file window.
    /// A folder from elsewhere is added as a project on New; a chat only says where to drop it.
    func drop(_ dropped: [URL]) -> Bool {
        let here = hereProject
        let folders = dropped.filter { url in
            Mention.isFolder(url) && here.flatMap { Mention.inside(url, root: $0.path) } == nil
        }
        if screen == .new, !folders.isEmpty { return dropFolder(folders) }
        if let f = folders.first {
            problem = "\(f.lastPathComponent) is a folder. Drop it on a new chat to add it as a project."
        }
        let urls = dropped.filter { !folders.contains($0) }
        guard let p = here else { return attachText(urls) }
        let inside = urls.compactMap { Mention.inside($0, root: p.path) }
        for path in inside { attach(Attach(path: path)) }
        return !inside.isEmpty
    }

    /// Files you chose in the Mac's file window, in Recents: their text goes with this message
    /// (F6). Not text, or over 200 KB, is refused here; a secret's name is refused by the core.
    @discardableResult
    func attachText(_ urls: [URL]) -> Bool {
        var took = false
        for url in urls {
            let name = url.lastPathComponent
            guard let data = try? Data(contentsOf: url), data.count <= Mention.textBytes else {
                problem = "\(name) couldn't be attached: it's over 200 KB, or couldn't be read."
                continue
            }
            guard let text = String(data: data, encoding: .utf8) else {
                problem = "\(name) couldn't be attached: it isn't text."
                continue
            }
            attach(Attach(path: name, text: text))
            took = true
        }
        return took
    }

    /// A folder is taken anywhere on the sidebar; a chat only on a project, `p`.
    @discardableResult
    func drop(_ items: [SidebarDrop], on p: ProjectInfo?) -> Bool {
        let files = items.compactMap { if case .url(let url) = $0, url.isFileURL { url } else { nil } }
        if !files.isEmpty { return dropFolder(files) }
        guard let p else { return false }
        return dropChats(items.compactMap { if case .text(let text) = $0 { text } else { nil } }, into: p)
    }

    /// What a Recents chat carries when dragged: its id, as text.
    static func dragged(_ c: ChatSummary) -> String { c.project == nil ? "chat:\(c.chat)" : "" }

    /// Chats dropped on a project: Recents chats move into it, as Move to Project does.
    func dropChats(_ items: [String], into p: ProjectInfo) -> Bool {
        let ids = items.compactMap { $0.hasPrefix("chat:") ? UInt64($0.dropFirst(5)) : nil }
        let moving = ids.filter { id in chats.contains { $0.chat == id && $0.project == nil } }
        guard !p.missing, !moving.isEmpty else { return false }
        for id in moving { moveChat(id, to: p.project) }
        return true
    }

    func unattach(_ a: Attach) {
        attached[screen]?.removeAll { $0 == a }
    }

    private func attach(_ a: Attach) {
        var list = attached[screen] ?? []
        if !list.contains(a), list.count < 20 { list.append(a) }  // the core takes at most 20
        attached[screen] = list
    }
}

import Foundation
import Testing

@testable import Localsmith

/// F17: the Files panel's tabs, tree, filter and refusals.
private final class Core: Asking {
    var asked: [Ask] = []
    var folders: [String: [Entry]] = [:]
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatList:
            done(
                .success(
                    .chats([
                        ChatSummary(chat: 1, title: "c", model: "m", effort: nil, state: .done, updated: 1, project: 2)
                    ])))
        case .filesList(_, let path, _): done(.success(.listed(folders[path] ?? [], more: false)))
        case .filesRead(_, let path) where path == ".env":
            done(.failure(Problem(code: "failed", text: ".env is a secret, so it isn't shown")))
        case .filesRead: done(.success(.opened(content: "TAX = 0.2\n", size: 10)))
        case .filesFind: done(.success(.found([Found(path: "src/cart.py", folder: false, secret: false, size: 9)])))
        default: done(.success(.done))
        }
    }
}

private func file(_ n: String, folder: Bool = false) -> Entry {
    Entry(name: n, folder: folder, secret: false, ignored: false)
}

@MainActor
private func model(_ core: Core) -> AppModel {
    let m = AppModel(link: core)
    m.refresh()
    m.projects = [ProjectInfo(project: 2, name: "shop", path: "/p/shop", missing: false, env: false, notes: .absent)]
    return m
}

@Test func oneClickReplacesTheTemporaryTabADoubleClickKeepsIt() {
    var b = Browser()
    b.open("a.py")
    b.open("b.py")
    #expect(b.tabs == [.init(path: "b.py", kept: false)], "the temporary tab was replaced")
    b.open("b.py", keep: true)
    b.open("c.py")
    #expect(b.tabs.map(\.path) == ["b.py", "c.py"] && b.current == "c.py")
    b.close("c.py")
    #expect(b.current == "b.py")
    b.open("d.py", keep: true)
    b.closeOthers()
    #expect(b.tabs.map(\.path) == ["d.py"])
}

@Test func theTreeShowsOpenFoldersUnderTheirParents() {
    var b = Browser()
    b.folders = [".": [file("src", folder: true), file("a.py")], "src": [file("cart.py")]]
    #expect(b.rows().map(\.path) == ["src", "a.py"])
    b.expanded = ["src"]
    #expect(b.rows().map { "\($0.path)@\($0.depth)" } == ["src@0", "src/cart.py@1", "a.py@0"])
    b.collapseAll()
    #expect(b.rows().count == 2)
    #expect(Browser.crumbs("src/cart.py") == "src / cart.py")
    #expect(Browser.isMarkdown("README.MD") && !Browser.isMarkdown("a.py"))
}

@MainActor @Test func openingLoadsTheTopAndClosesTasksAndRecentsHasNoPanel() {
    let core = Core()
    core.folders = [".": [file("src", folder: true)], "src": [file("cart.py")]]
    let m = model(core)
    m.tasksOpen = [1]
    m.toggleFiles(in: 1)
    #expect(m.filesOpen == [1] && m.tasksOpen.isEmpty, "one panel at a time")
    #expect(core.asked.contains(.filesList(project: 2, path: ".", chat: 1)))
    let p = m.projects[0]
    m.toggleFolder("src", in: p, chat: 1)
    #expect(m.browsers[2]?.rows().map(\.path) == ["src", "src/cart.py"])
    m.apply(.tasks(TasksEvent(chat: 1, tasks: [TaskItem(text: "x", done: false)])))
    #expect(!m.tasksOpen.contains(1), "a list starting doesn't push Files aside")
    let recents = AppModel(link: core)
    recents.toggleFiles(in: 99)
    #expect(recents.filesOpen.isEmpty)
}

@MainActor @Test func aFileShowsItsTextASecretShowsOnlyWhy() {
    let core = Core()
    let m = model(core)
    let p = m.projects[0]
    m.openFile("src/cart.py", in: p)
    #expect(m.browsers[2]?.shown["src/cart.py"] == .success("TAX = 0.2\n"))
    m.openFile(".env", in: p)
    guard case .failure(let why) = m.browsers[2]?.shown[".env"] else {
        Issue.record("a secret was shown")
        return
    }
    #expect(why.text.contains("secret"))
}

@MainActor @Test func theFilterMatchesNamesAndAddToChatAttaches() {
    let core = Core()
    let m = model(core)
    let p = m.projects[0]
    m.filterFiles("cart", in: p)
    #expect(core.asked.last == .filesFind(project: 2, text: "cart"))
    #expect(m.browsers[2]?.found.map(\.path) == ["src/cart.py"])
    m.filterFiles("", in: p)
    #expect(m.browsers[2]?.found.isEmpty == true)
    m.addToChat("src/cart.py", chat: 1)
    m.addToChat("src/cart.py", chat: 1)
    #expect(m.attached[.chat(1)] == [Attach(path: "src/cart.py")])
}

import AppKit
import SwiftUI
import Testing

@testable import Localsmith

/// 23 Dec: clicks in the Files panel waited for a second click, and opening a panel for the chat.
private final class Core: Asking {
    var held: [() -> Void] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        guard case .filesRead(_, let path) = ask else { return }
        held.append { done(.success(.opened(content: path, size: 1))) }
    }
}

@MainActor private func views<T: NSView>(_ v: NSView, _ type: T.Type) -> [T] {
    (v as? T).map { [$0] } ?? v.subviews.flatMap { views($0, type) }
}

@MainActor private func mouse(
    _ type: NSEvent.EventType, clicks: Int = 1, _ keys: NSEvent.ModifierFlags = []
) -> NSEvent {
    NSEvent.mouseEvent(
        with: type, location: .zero, modifierFlags: keys, timestamp: 0, windowNumber: 0, context: nil, eventNumber: 1,
        clickCount: clicks, pressure: 1)!
}

@MainActor @Test func aFileOpensAsTheMouseGoesDownAndADoubleClickKeepsIt() throws {
    let model = AppModel(link: Core())
    let project = ProjectInfo(project: 1, name: "a", path: "/tmp/a", missing: false, env: false, notes: .absent)
    var b = Browser()
    b.folders["."] = [Entry(name: "a.py", folder: false, secret: false, ignored: false)]
    model.browsers[1] = b
    let host = NSHostingView(rootView: FilesPanel(model: model, chat: 1, project: project))
    host.frame = NSRect(x: 0, y: 0, width: 501, height: 400)
    host.layoutSubtreeIfNeeded()
    let row = try #require(views(host, PressWatch.Pressed.self).first)
    #expect(row.frame.width > 400 && row.frame.height > 18, "the whole row can be clicked")
    row.mouseDown(with: mouse(.leftMouseDown))
    #expect(model.browsers[1]?.tabs == [.init(path: "a.py", kept: false)], "at once, with no second click to wait for")
    row.mouseDown(with: mouse(.leftMouseDown, clicks: 2))
    #expect(model.browsers[1]?.tabs == [.init(path: "a.py", kept: true)])
    #expect(row.takes(mouse(.leftMouseDown)))
    #expect(!row.takes(mouse(.leftMouseDown, .control)) && !row.takes(mouse(.rightMouseDown)), "the menu still opens")
}

@MainActor @Test func theLastFileStaysUntilTheNextIsHere() {
    let core = Core()
    let model = AppModel(link: core)
    let project = ProjectInfo(project: 1, name: "a", path: "/tmp/a", missing: false, env: false, notes: .absent)
    model.openFile("a.py", in: project)
    #expect(model.browsers[1]?.visible == "a.py", "nothing to keep yet")
    core.held.removeFirst()()
    model.openFile("b.py", in: project)
    #expect(model.browsers[1]?.current == "b.py" && model.browsers[1]?.visible == "a.py")
    model.openFile("c.py", in: project)
    #expect(model.browsers[1]?.visible == "a.py", "nor does a quick third click empty it")
    core.held.removeLast()()
    #expect(model.browsers[1]?.visible == "c.py")
    model.browsers[1]?.close("c.py")
    #expect(model.browsers[1]?.visible == nil)
}

@MainActor @Test func aChatIsMeasuredAheadForItsPanels() async throws {
    let text = "Measured ahead for a panel, with enough words to wrap onto another line when it is narrow."
    let rows: [ChatRow] = (1...20).map { .agent(id: $0, text: text) }
    let host = NSHostingView(rootView: ChatList(chat: 77, rows: rows))
    host.frame = NSRect(x: 0, y: 0, width: 1111, height: 500)
    host.layoutSubtreeIfNeeded()
    func ready(_ width: Int) -> Int { Lister.measured.keys.filter { $0.width == width }.count }
    #expect(ready(1111) == 20 && ready(610) == 0)
    for _ in 0..<60 where ready(610) < 20 { try await Task.sleep(for: .milliseconds(50)) }
    #expect(ready(610) == 20 && ready(810) == 20, "Files and Tasks beside it: \(ready(610)), \(ready(810))")
}

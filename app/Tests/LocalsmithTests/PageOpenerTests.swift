import Foundation
import Testing

@testable import Localsmith

/// Open in Browser: only pages, only inside the project, only once the core has opened the file.
private final class Core: Asking {
    var asked: [Ask] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        guard case .filesRead(_, let path) = ask else { return done(.success(.done)) }
        done(
            path == "out.html"
                ? .failure(Problem(code: "failed", text: "out.html leads outside the project"))
                : .success(.opened(content: "<p>", size: 3)))
    }
}

private let shop = ProjectInfo(project: 2, name: "shop", path: "/p/shop", missing: false, env: false, notes: .absent)

private func step(_ id: UInt64, _ tool: String, _ text: String, _ state: StepState = .done) -> ChatRow {
    .step(id: id, text: text, problem: false, tool: tool, state: state)
}

private func pages(_ rows: [ChatRow]) -> [String] {
    PageOpener.mark(rows).compactMap {
        guard case .step(let id, _, _, _, _, let page?) = $0 else { return nil }
        return "\(id) \(page)"
    }
}

@Test func theLastStepThatMadeAPageOffersItUnlessItWasDeletedAfter() {
    let made = step(1, "create_file", "Create index.html · created")
    let edited = step(2, "edit_file", "Edit ./index.html")
    #expect(pages([made, edited]) == ["2 index.html"], "one button, on the newest")
    #expect(pages([made, step(3, "delete_file", "Delete index.html")]) == [])
    #expect(pages([step(3, "delete_file", "Delete index.html"), made]) == ["1 index.html"], "made again")
    #expect(pages([made, step(4, "edit_file", "Edit index.html · denied", .denied)]) == ["1 index.html"])
    #expect(
        pages([
            step(5, "create_file", "Create a.py"), step(6, "read_file", "Read b.html"),
            step(7, "run_command", "Create c.html"), .agent(id: 8, text: "Create d.html"),
        ]) == [], "only pages, and only the app's own record of making one")
    var saved = Message(
        message: 9, role: .tool, text: "Create site/INDEX.HTM", thinking: nil, state: .done, model: nil, time: 1)
    saved.step = StepInfo(tool: "create_file", state: .done)
    #expect(
        ChatRow.build([saved], live: [:], names: [:]) == [
            .step(id: 9, text: "Create site/INDEX.HTM", problem: false, tool: "create_file", page: "site/INDEX.HTM")
        ], "the chat's own rows carry it")
}

@MainActor @Test func aPageOpensOnlyOnceTheCoreHasOpenedItsFile() {
    let core = Core()
    let m = AppModel(link: core)
    var shown: [String] = []
    m.showPage = {
        shown.append($0.path)
        return true
    }
    m.openPage("site/index.html", in: shop)
    #expect(core.asked == [.filesRead(project: 2, path: "site/index.html")])
    #expect(shown == ["/p/shop/site/index.html"] && m.problem == nil)
    m.openPage("out.html", in: shop)
    #expect(shown.count == 1 && m.problem == "out.html leads outside the project")
    core.asked = []
    for bad in ["../x.html", "a/../../x.html", "/etc/x.html", "run.command", "a.html.sh"] {
        m.problem = nil
        m.openPage(bad, in: shop)
        #expect(m.problem != nil, "\(bad)")
    }
    m.openPage("index.html", in: nil)
    #expect(core.asked.isEmpty && shown.count == 1)
    m.showPage = { _ in false }
    m.openPage("index.html", in: shop)
    #expect(m.problem == "No browser was found to open index.html")
}

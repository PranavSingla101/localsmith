import Foundation
import Testing

@testable import Localsmith

/// F15: `@file`, line ranges, part or all, and dropping files.
private final class FakeCore: Asking {
    var asked: [Ask] = []
    var found: [Found] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        if case .filesFind = ask { return done(.success(.found(found))) }
        done(.success(.done))
    }
}

private func file(_ path: String, size: UInt64 = 100, folder: Bool = false, secret: Bool = false) -> Found {
    Found(path: path, folder: folder, secret: secret, size: size)
}

@MainActor
private func inProject(_ core: FakeCore) -> AppModel {
    let m = AppModel(link: core)
    m.projects = [ProjectInfo(project: 2, name: "shop", path: "/p/shop", missing: false, env: false, notes: .absent)]
    m.newProject = 2
    return m
}

@Test func theWordAfterAtIsWhatYoureTyping() {
    #expect(Mention.typing("look at @car") == "car")
    #expect(Mention.typing("@") == "")
    #expect(Mention.typing("mail me@x.com then") == nil)
    #expect(Mention.typing("@cart.py done") == nil, "a space ends it")
    #expect(Mention.name("cart.py:20-60") == "cart.py")
}

@Test func lineRangesReadAsTyped() {
    #expect(Mention.lines("cart.py:20-60")! == (20, 60))
    #expect(Mention.lines("cart.py:7")! == (7, 7))
    for bad in ["cart.py", "cart.py:", "cart.py:0", "cart.py:9-3", "cart.py:a-b", "cart.py:1-2-3"] {
        #expect(Mention.lines(bad) == nil, "\(bad)")
    }
}

@Test func onlyABigFileAttachedWholeAsksPartOrAll() {
    let big = file("big.py", size: 40_000)
    #expect(Mention.big(big, word: "big"))
    #expect(!Mention.big(big, word: "big.py:1-50"), "lines chosen: no question")
    #expect(!Mention.big(file("small.py"), word: "small"))
    #expect(!Mention.big(file("src", size: 99_999, folder: true), word: "src"))
}

@Test func onlyFilesInsideTheProjectAreDropped() {
    #expect(Mention.inside(URL(fileURLWithPath: "/p/shop/src/a.py"), root: "/p/shop") == "src/a.py")
    #expect(Mention.inside(URL(fileURLWithPath: "/p/shop/../other/a.py"), root: "/p/shop") == nil)
    #expect(Mention.inside(URL(fileURLWithPath: "/p/shopping/a.py"), root: "/p/shop") == nil)
    #expect(Mention.inside(URL(fileURLWithPath: "/p/shop"), root: "/p/shop") == nil)
}

@MainActor @Test func pickingAttachesTheFileWithItsLinesAndSendsIt() {
    let core = FakeCore()
    core.found = [file("src/cart.py")]
    let m = inProject(core)
    m.drafts[.new] = "why @cart.py:20-60"
    m.typed(m.drafts[.new]!)
    #expect(core.asked.last == .filesFind(project: 2, text: "cart.py"))
    #expect(m.found.map(\.path) == ["src/cart.py"])
    m.pick(m.found[0])
    #expect(m.attached[.new] == [Attach(path: "src/cart.py", from: 20, to: 60)])
    #expect(m.drafts[.new] == "why @src/cart.py ")
    #expect(m.found.isEmpty)
    m.send()
    let sent = core.asked.first { if case .chatCreate = $0 { true } else { false } }
    #expect(
        sent
            == .chatCreate(text: "why @src/cart.py", project: 2, files: [Attach(path: "src/cart.py", from: 20, to: 60)])
    )
    #expect(m.attached[.new] == nil, "sent once")
}

@MainActor @Test func aBigFileWaitsForPartOrAll() {
    let core = FakeCore()
    let m = inProject(core)
    let big = file("data.json", size: 80_000)
    m.drafts[.new] = "@data"
    m.pick(big)
    #expect(m.choosing == big && m.attached[.new] == nil, "nothing attached yet")
    m.pick(big, all: false)
    #expect(m.drafts[.new] == "@data.json:", "you type the lines")
    #expect(m.attached[.new] == nil)
    m.drafts[.new] = "@data"
    m.pick(big, all: true)
    #expect(m.attached[.new] == [Attach(path: "data.json")])
}

@MainActor @Test func recentsNeverAsksOrAttaches() {
    let core = FakeCore()
    let m = AppModel(link: core)
    m.typed("@cart")
    #expect(!core.asked.contains { if case .filesFind = $0 { true } else { false } })
    #expect(!m.drop([URL(fileURLWithPath: "/p/shop/a.py")]))
    #expect(m.attached.isEmpty)
}

@MainActor @Test func droppingAttachesOnlyWhatsInsideAndAtMost20() {
    let core = FakeCore()
    let m = inProject(core)
    #expect(m.drop([URL(fileURLWithPath: "/p/shop/a.py"), URL(fileURLWithPath: "/etc/hosts")]))
    #expect(m.attached[.new] == [Attach(path: "a.py")])
    _ = m.drop((0..<30).map { URL(fileURLWithPath: "/p/shop/f\($0)") })
    #expect(m.attached[.new]?.count == 20)
    m.unattach(Attach(path: "a.py"))
    #expect(m.attached[.new]?.contains(Attach(path: "a.py")) == false)
}

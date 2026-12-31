import Foundation
import Testing

@testable import Localsmith

/// A core that answers at once from a table, and keeps what it was asked.
private final class FakeCore: Asking {
    var asked: [Ask] = []
    var answer: (Ask) -> Result<Reply, Problem> = { _ in .success(.done) }
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        done(answer(ask))
    }
}

private func chat(_ id: UInt64, in project: UInt64?) -> ChatSummary {
    ChatSummary(chat: id, title: "c\(id)", model: "m", effort: nil, state: .done, updated: id, project: project)
}

private func info(_ id: UInt64, _ name: String, notes: NotesState = .off) -> ProjectInfo {
    ProjectInfo(project: id, name: name, path: "/Users/me/Code/\(name)", missing: false, env: false, notes: notes)
}

private func look(tokens: UInt32 = 3) -> FolderLook {
    FolderLook(
        notes: NotesFile(file: "AGENTS.md", text: "Use tabs.", tokens: tokens, hash: "9f2c"), control: ["Makefile"],
        secrets: [".env"], linksOut: [], projectsInside: 0, looked: 12, stopped: false, warning: nil)
}

@MainActor
private func setUp(_ answer: @escaping (Ask) -> Result<Reply, Problem>) -> (FakeCore, AppModel) {
    let core = FakeCore()
    core.answer = answer
    return (core, AppModel(link: core))
}

@MainActor @Test func chatsShowUnderTheirProjectAndTheRestInRecents() {
    let (core, m) = setUp { _ in
        .success(.chats([chat(1, in: 7), chat(2, in: nil), chat(3, in: 7)], projects: [info(7, "orderledger")]))
    }
    m.refresh()
    #expect(core.asked == [.chatList])
    #expect(m.projects.map(\.name) == ["orderledger"])
    #expect(m.chats(in: 7).map(\.chat) == [3, 1])
    #expect(m.chats(in: nil).map(\.chat) == [2])
}

@MainActor @Test func aChosenFolderIsOnlyLookedAtUntilYouAddItWithNotesOffUnlessYouTurnThemOn() {
    let (core, m) = setUp { a in
        switch a {
        case .projectAdd(_, nil, _, _): .success(.project(nil, look: look()))
        case .projectAdd: .success(.project(info(7, "shop"), look: look()))
        default: .success(.chats([], projects: [info(7, "shop")]))
        }
    }
    m.lookAt("/Users/me/Code/shop")
    #expect(core.asked == [.projectAdd(path: "/Users/me/Code/shop")], "nothing saved yet")
    #expect(m.adding?.look.control == ["Makefile"])
    m.confirmAdd(useNotes: false)
    #expect(core.asked[1] == .projectAdd(path: "/Users/me/Code/shop", save: true))
    #expect(m.adding == nil && m.screen == .new && m.newProject == 7, "New opens in the new project")
    m.lookAt("/Users/me/Code/shop")
    m.confirmAdd(useNotes: true)
    #expect(
        core.asked.last { $0.name == "project.add" }
            == .projectAdd(path: "/Users/me/Code/shop", save: true, notes: "9f2c"))
}

@MainActor @Test func choosingAFolderAgainSaysWhichProjectFromTheFirstLook() {
    let (core, m) = setUp { _ in .success(.project(nil, look: look())) }
    m.lookAt("/x/shop", again: 7)
    #expect(core.asked == [.projectAdd(path: "/x/shop", again: 7)], "else its own path is already added")
    m.confirmAdd(useNotes: false)
    #expect(core.asked.last { $0.name == "project.add" } == .projectAdd(path: "/x/shop", save: true, again: 7))
}

@MainActor @Test func notesOver2000TokensAreNeverApproved() {
    let (core, m) = setUp { a in
        if case .projectSet(_, nil, nil, nil, nil) = a {
            return .success(.project(info(7, "shop"), look: look(tokens: 2_001)))
        }
        return .success(.project(nil, look: look(tokens: 2_001)))
    }
    m.lookAt("/x/shop")
    m.confirmAdd(useNotes: true)
    #expect(core.asked.contains(.projectAdd(path: "/x/shop", save: true)), "added without notes")
    m.reviewNotes(7)
    let before = core.asked.count
    m.setNotes(7, use: true)
    #expect(core.asked.count == before, "nothing sent")
}

@MainActor @Test func notesAreTurnedOnByTheFingerprintYouSawAndOffWithAnEmptyOne() {
    let (core, m) = setUp { a in
        if case .projectSet(_, nil, nil, nil, nil) = a { return .success(.project(info(7, "shop"), look: look())) }
        return .success(.done)
    }
    m.setNotes(7, use: true)
    #expect(core.asked.isEmpty, "not without seeing them first")
    m.reviewNotes(7)
    #expect(m.adding?.project == 7)
    m.setNotes(8, use: true)
    #expect(core.asked.count == 1, "the notes seen were project 7's, so they approve nothing in project 8")
    m.setNotes(7, use: true)
    #expect(core.asked.contains(.projectSet(project: 7, notes: "9f2c")))
    m.setNotes(7, use: false)
    #expect(core.asked.contains(.projectSet(project: 7, notes: "")))
}

@MainActor @Test func removingSaysTheFolderStaysAndHowManyChatsMoveToRecents() {
    let six = (1...6).map { chat($0, in: 7) }
    let (core, m) = setUp { _ in .success(.chats(six + [chat(9, in: nil)], projects: [info(7, "orderledger")])) }
    m.refresh()
    #expect(
        m.removeWarning(7)
            == "This removes orderledger from Localsmith. The folder and its files stay where they are. Its 6 chats move to Recents."
    )
    m.newProject = 7
    m.removeProject(7)
    #expect(core.asked.contains(.projectRemove(project: 7)))
    #expect(m.newProject == nil)
}

@MainActor @Test func newStartsInTheProjectYouWereInAndSendsIt() {
    let (core, m) = setUp { a in
        switch a {
        case .chatList: .success(.chats([chat(1, in: 7)], projects: [info(7, "shop")]))
        case .chatCreate: .success(.created(chat: 2, message: 5))
        default: .success(.messages([], more: false))
        }
    }
    m.refresh()
    m.open(.chat(1))
    m.open(.new)
    #expect(m.newProject == 7)
    m.drafts[.new] = "fix it"
    m.send()
    #expect(core.asked.contains(.chatCreate(text: "fix it", project: 7)))
    m.newChat(in: nil)
    #expect(m.newProject == nil && m.screen == .new)
}

@MainActor @Test func newStartsInManualAndSendsTheModeYouChoseOnlyInAProject() {
    let (core, m) = setUp { a in
        switch a {
        case .chatList: .success(.chats([], projects: [info(7, "shop")]))
        case .chatCreate: .success(.created(chat: 2, message: 5))
        default: .success(.messages([], more: false))
        }
    }
    m.refresh()
    m.newChat(in: nil)
    #expect(m.shownMode() == nil, "No project hides the mode")
    m.newChat(in: 7)
    #expect(m.shownMode() == .manual)
    m.choose(mode: .plan)
    #expect(m.shownMode() == .plan && core.asked.allSatisfy { if case .chatSet = $0 { false } else { true } })
    m.drafts[.new] = "fix it"
    m.send()
    #expect(core.asked.contains(.chatCreate(text: "fix it", project: 7, mode: .plan)))
    #expect(m.newMode == .manual, "once sent, New is back in Manual")
    m.newChat(in: 7)
    m.choose(mode: .acceptEdits)
    #expect(m.shownMode() == .acceptEdits)
    m.newChat(in: 7)
    #expect(m.shownMode() == .manual, "the next new chat starts in Manual again")
    m.choose(mode: .acceptEdits)
    m.newProject = nil
    m.drafts[.new] = "hi"
    m.send()
    #expect(core.asked.contains(.chatCreate(text: "hi")), "a Recents chat sends no mode")
}

@MainActor @Test func aChatShowsItsOwnModeAndYourChoiceIsSentForIt() {
    var inProject = chat(1, in: 7)
    inProject.mode = .acceptEdits
    let (core, m) = setUp { a in
        switch a {
        case .chatList: .success(.chats([inProject, chat(2, in: nil)], projects: [info(7, "shop")]))
        case .chatSet: .success(.done)
        default: .success(.messages([], more: false))
        }
    }
    m.refresh()
    m.open(.chat(1))
    #expect(m.shownMode() == .acceptEdits)
    m.choose(mode: .plan)
    #expect(core.asked.contains(.chatSet(chat: 1, mode: .plan)))
    m.open(.chat(2))
    #expect(m.shownMode() == nil, "a Recents chat has no mode to show")
    #expect(ModeMenu.modes.map(\.0) == [.manual, .plan, .acceptEdits])
}

@MainActor @Test func aRecentsChatMovesIntoAProject() {
    let (core, m) = setUp { _ in .success(.done) }
    m.moveChat(3, to: 7)
    #expect(core.asked.first == .chatSet(chat: 3, project: 7))
}

@MainActor @Test func approvingAPlanShowsTheNewModeAtOnceAndKeepPlanningDoesNot() {
    var planning = chat(1, in: 7)
    planning.mode = .plan
    let (core, m) = setUp { a in
        switch a {
        case .chatList: .success(.chats([planning], projects: [info(7, "shop")]))
        case .answer: .success(.done)
        default: .success(.messages([], more: false))
        }
    }
    m.refresh()
    m.open(.chat(1))
    #expect(m.shownMode() == .plan)
    var at = Date(timeIntervalSince1970: 1_796_342_400)
    m.now = { at }
    let card = { (id: String) in
        AskEvent(
            chat: 1, message: 5, approval: id, kind: "plan", fingerprint: "e07a",
            shows: Shows(what: "Approve this plan?", detail: "1. Fix it", risk: nil, always: false))
    }
    m.apply(.ask(card("p1")))
    at += 1
    m.answer(.deny, in: 1)
    #expect(m.shownMode() == .plan, "Keep planning stays in Plan")
    m.apply(.ask(card("p2")))
    at += 1
    m.answer(.acceptEdits, in: 1)
    #expect(m.shownMode() == .acceptEdits)
    #expect(core.asked.filter { if case .answer = $0 { true } else { false } }.count == 2)
}

@MainActor @Test func noLlamaServerYetOffersSettingsOnItsModelsTab() {
    let (_, m) = setUp { _ in .success(.done) }
    var opened = 0
    m.showSettings = { opened += 1 }
    m.apply(.error(ErrorEvent(code: "failed", text: "the model isn't free", chat: nil)))
    #expect(m.problemAction() == nil)
    m.fixProblem()
    #expect(opened == 0, "other problems have no Settings button")
    m.apply(.error(ErrorEvent(code: "failed", text: "choose llama.cpp's llama-server first", chat: 1)))
    #expect(m.problemAction() == "Choose llama-server…")
    m.fixProblem()
    #expect(opened == 1 && m.settingsTab == .models)
}

@MainActor @Test func theCheckCommandIsSentAsTypedAndEmptyTurnsItOff() {
    let (core, m) = setUp { _ in .success(.project(info(7, "shop"), look: look())) }
    m.setCheck(7, to: "  make test \n")
    m.setCheck(7, to: "")
    #expect(core.asked.contains(.projectSet(project: 7, check: "make test")))
    #expect(core.asked.contains(.projectSet(project: 7, check: "")))
}

// MARK: Dropped folders

/// A real folder in a new temporary place, and its real path, as the core saves it.
private func folder(_ name: String) throws -> (url: URL, path: String) {
    let url = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        .appendingPathComponent(name)
    try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
    return (url, try #require(try url.resourceValues(forKeys: [.canonicalPathKey]).canonicalPath))
}

private func info(at path: String, missing: Bool = false) -> ProjectInfo {
    ProjectInfo(project: 7, name: "shop", path: path, missing: missing, env: false, notes: .off)
}

@MainActor private func dropping() -> (FakeCore, AppModel) {
    setUp { if case .projectAdd = $0 { .success(.project(nil, look: look())) } else { .success(.done) } }
}

@MainActor @Test func aFolderDroppedOnNewIsLookedAtAndNothingIsSaved() throws {
    let (core, m) = dropping()
    let shop = try folder("shop")
    m.drafts[.new] = "Fix the tests"
    #expect(m.drop([shop.url]))
    #expect(core.asked == [.projectAdd(path: shop.path)], "a look, with no save")
    #expect(m.adding?.path == shop.path && m.problem == nil)
    #expect(m.drafts[.new] == "Fix the tests" && m.attached.isEmpty)
}

@MainActor @Test func aFolderDroppedWhileAnotherProjectIsChosenIsLookedAtToo() throws {
    let (core, m) = dropping()
    (m.projects, m.newProject) = ([info(7, "orderledger")], 7)
    let shop = try folder("shop")
    #expect(m.drop([shop.url]))
    #expect(core.asked == [.projectAdd(path: shop.path)])
}

@MainActor @Test func aFolderInsideTheChosenProjectIsStillAttached() throws {
    let (core, m) = dropping()
    let shop = try folder("shop")
    let src = shop.url.appendingPathComponent("src")
    try FileManager.default.createDirectory(at: src, withIntermediateDirectories: true)
    (m.projects, m.newProject) = ([info(at: shop.url.standardizedFileURL.path)], 7)
    #expect(m.drop([src]))
    #expect(m.attached[.new] == [Attach(path: "src")] && core.asked.isEmpty && m.adding == nil)
}

@MainActor @Test func aProjectsOwnFolderDroppedOpensNewInIt() throws {
    let (core, m) = dropping()
    let shop = try folder("shop")
    m.projects = [info(at: shop.path)]
    let link = shop.url.deletingLastPathComponent().appendingPathComponent("link/")
    try FileManager.default.createSymbolicLink(at: link, withDestinationURL: shop.url)
    for url in [shop.url, link.appendingPathComponent(".")] {
        (m.screen, m.newProject) = (.chat(3), nil)
        #expect(m.dropFolder([url]))
        #expect(m.screen == .new && m.newProject == 7 && m.adding == nil, "\(url)")
    }
    #expect(!core.asked.contains { $0.name == "project.add" })
    m.projects = [info(at: shop.path, missing: true)]
    m.dropFolder([shop.url])
    #expect(core.asked.contains { $0.name == "project.add" }, "a missing one isn't opened; the core answers")
}

@MainActor @Test func inAChatADroppedFolderOnlySaysWhereToDropIt() throws {
    let (core, m) = dropping()
    m.screen = .chat(3)
    #expect(!m.drop([try folder("shop").url]))
    #expect(m.problem == "shop is a folder. Drop it on a new chat to add it as a project.")
    #expect(core.asked.isEmpty && m.adding == nil && m.screen == .chat(3))
}

@MainActor @Test func twoFoldersFilesAndAppsAreNotAddedAsAProject() throws {
    let (core, m) = dropping()
    #expect(!m.dropFolder([try folder("a").url, try folder("b").url]))
    #expect(m.problem == "Drop one project's folder at a time.")
    #expect(!m.dropFolder([URL(fileURLWithPath: "/etc/hosts"), try folder("Tool.app").url]))
    #expect(core.asked.isEmpty && m.adding == nil)
}

@MainActor @Test func theSidebarTakesAFolderAnywhereAndAChatOnAProject() throws {
    let row = info(7, "orderledger")
    let (core, m) = setUp {
        if case .projectAdd = $0 { return .success(.project(nil, look: look())) }
        return .success(.chats([chat(4, in: nil)], projects: [row]))
    }
    m.refresh()
    let shop = try folder("shop")
    #expect(m.drop([.url(shop.url)], on: row))
    #expect(core.asked.last == .projectAdd(path: shop.path) && m.adding?.path == shop.path)
    let before = core.asked.count
    #expect(m.drop([.text("chat:4")], on: row))
    #expect(core.asked.dropFirst(before).first == .chatSet(chat: 4, project: 7), "the chat moves in")
    #expect(!m.drop([.text("chat:4")], on: nil), "a chat dropped beside the projects stays")
    #expect(m.drop([.url(shop.url)], on: nil), "a folder is taken anywhere on the list")
}

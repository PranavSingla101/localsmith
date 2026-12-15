import Foundation
import Testing

@testable import Localsmith

/// F21: a notification says approval is needed or a task failed, only while Localsmith isn't in
/// front; it shows no code or secret and answers nothing. The Dock badge is the page's count.
private final class Core: Asking {
    var asks: [Ask] = []
    var order: [Attention] = []

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asks.append(ask)
        switch ask {
        case .chatList:
            let chat = ChatSummary(
                chat: 1, title: "use key sk-secret-1", model: "m", effort: nil, state: .working, updated: 1, project: 2)
            let shop = ProjectInfo(
                project: 2, name: "shop", path: "/p/shop", missing: false, env: false, notes: .absent)
            done(.success(.chats([chat], projects: [shop])))
        case .chatOpen: done(.success(.messages([], more: false)))
        case .missionGet:
            let facts = MissionFacts(
                needs: [], running: [], failed: [], done: [], projects: [], order: order, heading: "")
            done(.success(.mission(facts)))
        default: done(.success(.done))
        }
    }
}

@MainActor private final class Mac {
    var shown: [Alert] = []
    var back: [UInt64] = []
    var badges: [Int] = []
}

@MainActor private func away(_ core: Core) -> (AppModel, Mac) {
    let (m, mac) = (AppModel(link: core), Mac())
    m.refresh()
    m.inFront = { false }
    m.notify = { mac.shown.append($0) }
    m.withdraw = { mac.back.append($0) }
    m.badge = { mac.badges.append($0) }
    return (m, mac)
}

private func wants(_ kind: String, chat: UInt64 = 1) -> Event {
    .ask(
        AskEvent(
            chat: chat, message: 10, approval: "a1", kind: kind, fingerprint: "f",
            shows: Shows(what: "Run curl -H sk-secret-2", detail: "sk-secret-3", risk: "sk-secret-4", always: false)))
}

private func ended(_ state: TaskState) -> Event {
    .task(TaskEvent(chat: 1, message: 10, state: state, why: "sk-secret-5 in src/pay.py", tokens: nil))
}

@MainActor @Test func approvalsAndFailuresNameTheProjectAndNeverCodeOrSecrets() {
    let core = Core()
    let (m, mac) = away(core)
    for kind in ["command", "edit", "plan", "install", "sk-secret-6"] { m.apply(wants(kind)) }
    m.apply(ended(.failed))
    m.apply(ended(.interrupted))
    #expect(
        mac.shown.map(\.title) == Array(repeating: "Approval needed in shop", count: 5)
            + ["A task failed in shop", "A task was interrupted in shop"])
    #expect(mac.shown[0].body == "It wants to run a command. Click to review it.")
    #expect(!mac.shown.contains { "\($0)".contains("secret") || "\($0)".contains("pay.py") })
    m.apply(wants("edit", chat: 99))
    #expect(mac.shown.last?.title == "Approval needed", "a chat with no project names none")
}

@MainActor @Test func noneWhileInFrontOrTurnedOffOrForOtherEnds() {
    let core = Core()
    let (m, mac) = away(core)
    for s in [TaskState.working, .waiting, .done, .stopped] { m.apply(ended(s)) }
    m.alertsOn = { false }
    m.apply(wants("command"))
    m.apply(ended(.failed))
    m.alertsOn = { true }
    m.inFront = { true }
    m.apply(wants("command"))
    m.apply(ended(.failed))
    #expect(mac.shown.isEmpty)
}

@MainActor @Test func aClickOpensTheChatAndAnswersNothing() {
    let core = Core()
    let (m, mac) = away(core)
    m.apply(wants("command"))
    core.asks = []
    m.alertClicked(1)
    #expect(m.screen == .chat(1))
    #expect(core.asks == [.chatOpen(chat: 1)] && m.approvals[1] != nil, "the approval still waits")
    #expect(mac.back == [1], "taken back once you look")
    #expect(Alerts.chat(Alerts.id(1)) == 1)
    #expect(Alerts.chat("approval:1") == nil && Alerts.chat("chat:x") == nil)
}

@MainActor @Test func anApprovalThatEndsTakesItsNotificationBack() {
    let core = Core()
    let (m, mac) = away(core)
    m.apply(wants("command"))
    m.apply(.ended(EndedEvent(chat: 1, approval: "other", why: "Stopped")))
    #expect(mac.back.isEmpty)
    m.apply(.ended(EndedEvent(chat: 1, approval: "a1", why: "Stopped")))
    #expect(mac.back == [1])
}

@MainActor @Test func theDockBadgeIsWhatNeedsYou() {
    let core = Core()
    let (m, mac) = away(core)
    core.order = [1, 2, 3, 4, 5].map { Attention(key: "\($0)", rank: $0, kind: "k", title: "t") }
    m.open(.mission)
    #expect(mac.badges.last == 3, "approvals, failures and your notes")
    core.order = []
    m.loadMission()
    #expect(mac.badges.last == 0)
    core.order = [Attention(key: "1", rank: 1, kind: "k", title: "t")]
    m.loadMission()
    m.forgetAll()
    #expect(mac.badges.last == 0, "nothing is kept after deleting everything")
    #expect(mac.back == [1])
}

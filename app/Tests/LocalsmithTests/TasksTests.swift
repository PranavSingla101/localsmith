import Foundation
import Testing

@testable import Localsmith

/// F16: the Tasks panel shows the model's list, opens when a list starts, stays closed once
/// you close it, and comes back with the chat after a restart.
private final class Core: Asking {
    var tasks: [TaskItem] = []
    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        if case .chatOpen = ask { return done(.success(.messages([], more: false, tasks: tasks))) }
        done(.success(.done))
    }
}

private let list = [TaskItem(text: "Read cart.py", done: true), TaskItem(text: "Fix it", done: false)]

@MainActor @Test func aListStartingOpensThePanelAndShowsTheWholeList() {
    let core = Core()
    let m = AppModel(link: core)
    m.apply(.tasks(TasksEvent(chat: 4, tasks: list)))
    #expect(m.tasks[4] == list)
    #expect(m.tasksOpen.contains(4))
    #expect(AppModel.tally(list) == "1 of 2")
    #expect(AppModel.current(list) == 1)
}

@MainActor @Test func closedInAChatItStaysClosedAsTheListChanges() {
    let core = Core()
    let m = AppModel(link: core)
    m.apply(.tasks(TasksEvent(chat: 4, tasks: list)))
    m.toggleTasks(in: 4)
    #expect(!m.tasksOpen.contains(4))
    m.apply(.tasks(TasksEvent(chat: 4, tasks: [])))
    m.apply(.tasks(TasksEvent(chat: 4, tasks: list)))
    #expect(!m.tasksOpen.contains(4), "you closed it in this chat")
    m.apply(.tasks(TasksEvent(chat: 5, tasks: list)))
    #expect(m.tasksOpen.contains(5), "another chat still opens")
    m.toggleTasks(in: 4)
    #expect(m.tasksOpen.contains(4) && !m.tasksClosed.contains(4))
}

@MainActor @Test func openingAChatAfterARestartBringsItsList() {
    let core = Core()
    core.tasks = list
    let m = AppModel(link: core)
    m.open(.chat(7))
    #expect(m.tasks[7] == list)
    #expect(m.tasksOpen.contains(7))
}

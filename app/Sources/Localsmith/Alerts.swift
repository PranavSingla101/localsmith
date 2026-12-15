import Foundation
import UserNotifications

/// One Mac notification (F21). It names the project and what kind of thing happened, never the
/// chat's title, a command, a path or a reason: those can hold code or secrets, and a
/// notification shows on a locked screen.
struct Alert: Equatable {
    let chat: UInt64
    let title, body: String

    static func approval(_ a: AskEvent, project: String?) -> Alert {
        let what =
            switch a.kind {
            case "command": "It wants to run a command"
            case "edit": "It wants to change files"
            case "plan": "Its plan is ready to read"
            case "install": "It wants to install packages"
            default: "It needs your answer to go on"
            }
        return Alert(chat: a.chat, title: "Approval needed\(place(project))", body: "\(what). Click to review it.")
    }

    /// For a task that failed or was interrupted; nil for any other state.
    static func failure(_ t: TaskEvent, project: String?) -> Alert? {
        switch t.state {
        case .failed: Alert(chat: t.chat, title: "A task failed\(place(project))", body: "Click to see why.")
        case .interrupted:
            Alert(chat: t.chat, title: "A task was interrupted\(place(project))", body: "Click to see it.")
        default: nil
        }
    }

    private static func place(_ project: String?) -> String { project.map { " in \($0)" } ?? "" }
}

extension AppModel {
    /// Approvals and failures, only while Localsmith isn't in front and you haven't turned
    /// notifications off.
    func alert(_ a: Alert?) {
        guard let a, !inFront(), alertsOn() else { return }
        notify(a)
    }

    func projectName(of chat: UInt64) -> String? {
        chats.first { $0.chat == chat }?.project.flatMap(project)?.name
    }

    /// Clicking a notification opens its chat, at its approval panel if one waits. It answers nothing.
    func alertClicked(_ chat: UInt64) {
        open(.chat(chat))
    }
}

/// The Mac's side: one notification per chat, so a newer one takes the older one's place. They
/// carry no buttons; a click only opens the chat.
@MainActor
final class Alerts: NSObject, UNUserNotificationCenterDelegate {
    private let opened: (UInt64) -> Void
    private var center: UNUserNotificationCenter { .current() }

    init(opened: @escaping (UInt64) -> Void) {
        self.opened = opened
        super.init()
        center.delegate = self
    }

    /// macOS asks you once, the first time one is due; after that this only reads your answer.
    func post(_ a: Alert) {
        let content = UNMutableNotificationContent()
        (content.title, content.body, content.sound) = (a.title, a.body, .default)
        let request = UNNotificationRequest(identifier: Self.id(a.chat), content: content, trigger: nil)
        Task {
            guard (try? await center.requestAuthorization(options: [.alert, .sound, .badge])) == true else { return }
            try? await center.add(request)
        }
    }

    func withdraw(_ chat: UInt64) {
        center.removeDeliveredNotifications(withIdentifiers: [Self.id(chat)])
    }

    nonisolated static func id(_ chat: UInt64) -> String { "chat:\(chat)" }

    /// The chat a notification is for; nil for an id that isn't ours.
    nonisolated static func chat(_ id: String) -> UInt64? {
        id.hasPrefix("chat:") ? UInt64(id.dropFirst(5)) : nil
    }

    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter, didReceive response: UNNotificationResponse
    ) async {
        guard response.actionIdentifier == UNNotificationDefaultActionIdentifier,
            let chat = Self.chat(response.notification.request.identifier)
        else { return }
        await MainActor.run { opened(chat) }
    }
}

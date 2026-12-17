import SwiftUI

/// The Tasks panel (UI.md section 12, F16): the model's checklist beside the chat. Read-only:
/// only the model adds, ticks and removes steps; you steer it by message.
extension AppModel {
    /// A list arrived: kept, and the panel opens on its own when a list starts, unless you
    /// closed it in that chat.
    func showTasks(_ list: [TaskItem], in chat: UInt64) {
        let started = (tasks[chat] ?? []).isEmpty && !list.isEmpty
        tasks[chat] = list
        if started, !tasksClosed.contains(chat), !filesOpen.contains(chat) { tasksOpen.insert(chat) }
    }

    /// The symbol beside the title: open or close the panel. Closing it keeps it closed.
    func toggleTasks(in chat: UInt64) {
        if tasksOpen.remove(chat) != nil {
            tasksClosed.insert(chat)
        } else {
            tasksOpen.insert(chat)
            tasksClosed.remove(chat)
            filesOpen.remove(chat)  // one panel at a time
        }
    }

    /// "1 of 3": steps done, of all.
    static func tally(_ list: [TaskItem]) -> String {
        "\(list.filter(\.done).count) of \(list.count)"
    }

    /// The step being worked on: the first not done.
    static func current(_ list: [TaskItem]) -> Int? { list.firstIndex { !$0.done } }
}

struct TasksPanel: View {
    let tasks: [TaskItem]
    @State private var width: CGFloat = 300

    var body: some View {
        HStack(spacing: 0) {
            Rectangle().fill(Color(Look.lines)).frame(width: 1)
                .gesture(DragGesture().onChanged { width = min(460, max(240, width - $0.translation.width)) })
                .onTapGesture(count: 2) { width = 300 }
                .onHover { $0 ? NSCursor.resizeLeftRight.push() : NSCursor.pop() }
            VStack(alignment: .leading, spacing: 8) {
                Text("Tasks").font(.headline)
                if tasks.isEmpty {
                    Text("No tasks yet. The model adds them as it works.").foregroundStyle(Color(Look.quiet))
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 6) {
                        ForEach(Array(tasks.enumerated()), id: \.offset) { i, t in
                            row(t, now: i == AppModel.current(tasks))
                        }
                    }
                }
                if !tasks.isEmpty {
                    Text(AppModel.tally(tasks)).font(.caption).foregroundStyle(Color(Look.quiet))
                }
            }
            .padding(14).frame(width: width, alignment: .topLeading)
        }
        .accessibilityElement(children: .contain).accessibilityLabel("Tasks, read-only")
    }

    private func row(_ t: TaskItem, now: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: t.done ? "checkmark" : now ? "circle.fill" : "circle")
                .font(.system(size: now ? 8 : 10)).frame(width: 12)
            Text(t.text).foregroundStyle(t.done ? Color(Look.quiet) : .primary)
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(t.done ? "Done" : now ? "Working on" : "To do"): \(t.text)")
    }
}

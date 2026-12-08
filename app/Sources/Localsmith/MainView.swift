import AppKit
import SwiftUI

/// The main window (UI.md section 2): sidebar, then the chat or New. Panels come later.
struct MainView: View {
    @Bindable var model: AppModel

    var body: some View {
        NavigationSplitView(columnVisibility: columns) {
            Sidebar(model: model).navigationSplitViewColumnWidth(min: 200, ideal: 240, max: 320)
        } detail: {
            VStack(spacing: 0) {
                if let p = model.problem { problemBar(p) }
                switch model.screen {
                case .new: NewChat(model: model)
                case .chat(let id): ChatScreen(model: model, chat: id)
                }
            }
            .background(Color(Look.background))
        }
        .frame(minWidth: 900, minHeight: 600)
    }

    private var columns: Binding<NavigationSplitViewVisibility> {
        Binding(get: { model.sidebarShown ? .all : .detailOnly }, set: { model.sidebarShown = $0 != .detailOnly })
    }

    private func problemBar(_ p: String) -> some View {
        HStack {
            Image(systemName: "xmark.octagon").foregroundStyle(Color(Look.red))
            Text(p).textSelection(.enabled)
            Spacer()
            Button("Dismiss") { model.clearProblem() }.buttonStyle(.plain).foregroundStyle(Color(Look.quiet))
        }
        .padding(10).background(Color(Look.card))
    }
}

struct Sidebar: View {
    @Bindable var model: AppModel
    @State private var deleting: ChatSummary?

    var body: some View {
        List(selection: selected) {
            Label("New", systemImage: "plus").tag(AppModel.Screen.new)
            Section("Recents") {
                ForEach(model.chats, id: \.chat) { c in
                    HStack {
                        Text(c.title).lineLimit(1)
                        Spacer()
                        Mark(state: c.state)
                    }
                    .tag(AppModel.Screen.chat(c.chat))
                    .contextMenu {
                        Button("Export…") { export(c) }
                        Button("Delete…", role: .destructive) { deleting = c }
                    }
                }
            }
        }
        .scrollContentBackground(.hidden)
        .background(Color(Look.sidebar))
        .safeAreaInset(edge: .bottom) { RamCard(model: model).padding(10) }
        .confirmationDialog(
            "Delete \(deleting?.title ?? "")?",
            isPresented: .init(get: { deleting != nil }, set: { if !$0 { deleting = nil } })
        ) {
            Button("Delete", role: .destructive) { if let c = deleting { model.deleteChat(c.chat) } }
        } message: {
            Text("The chat and all its messages are deleted, and can't be brought back.")
        }
    }

    /// Saves the chat as Markdown where you choose.
    private func export(_ c: ChatSummary) {
        let panel = NSSavePanel()
        panel.nameFieldStringValue = c.title.replacingOccurrences(of: "/", with: "-") + ".md"
        panel.allowedContentTypes = [.init(filenameExtension: "md")!]
        if panel.runModal() == .OK, let url = panel.url { model.export(c.chat, to: url.path) }
    }

    private var selected: Binding<AppModel.Screen?> {
        Binding(get: { model.screen }, set: { if let s = $0 { model.open(s) } })
    }
}

private struct NewChat: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Spacer()
            Text("What would you like to do?").font(.title2)
            MessageBox(model: model, prompt: "Describe a task or ask a question", stop: nil)
            ModelMenu(model: model)
            Spacer()
        }
        .frame(maxWidth: Look.column).padding(24).frame(maxWidth: .infinity)
    }
}

private struct ChatScreen: View {
    @Bindable var model: AppModel
    let chat: UInt64

    private var names: [String: String] {
        Dictionary(model.models.map { ($0.model, $0.name) }, uniquingKeysWith: { a, _ in a })
    }

    var body: some View {
        let summary = model.chats.first { $0.chat == chat }
        VStack(spacing: 0) {
            HStack {
                Text(summary?.title ?? "").font(.headline).lineLimit(1)
                Text("This Mac · Private").font(.caption).foregroundStyle(Color(Look.quiet))
                Spacer()
            }
            .padding(.horizontal, 16).padding(.vertical, 10)
            Divider()
            ChatList(rows: ChatRow.build(model.messages[chat] ?? [], live: model.live, names: names)) {
                model.resume(chat)
            }
            VStack(spacing: 6) {
                if let card = model.approvals[chat] {
                    ApprovalPanel(model: model, chat: chat, card: card)
                }
                MessageBox(model: model, prompt: "Reply", stop: model.activeTask(in: chat))
                ModelMenu(model: model)
            }
            .frame(maxWidth: Look.column).padding(16).frame(maxWidth: .infinity)
        }
    }
}

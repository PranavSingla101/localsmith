import SwiftUI

/// neo's tools changed since they were reviewed: what changed, and what you'd be accepting (F22).
struct NeoChanged: Equatable {
    let chat: UInt64
    let changed: [String]
    let accept: String
}

extension AppModel {
    /// Whether a chat may use websites now, as the core last said.
    func browsing(_ chat: UInt64) -> Bool {
        chats.first { $0.chat == chat }?.browser ?? false
    }

    /// The Browser switch. Turning it on connects to BrowserOS neo; it stays off, and you're
    /// asked, if neo's tools changed. `accept` is only ever what you were shown.
    func browse(_ on: Bool, in chat: UInt64, accept: String? = nil) {
        neoChanged = nil
        browserWarnings[chat] = nil
        ask(.chatBrowse(chat: chat, on: on, accept: accept)) { [weak self] r in
            guard case .browsing(let b) = r else { return }
            if let print = b.accept, !b.on {
                self?.neoChanged = NeoChanged(chat: chat, changed: b.changed, accept: print)
            }
            if b.on { self?.browserWarnings[chat] = b.warning }
            self?.refresh()
        }
    }

    /// You read what changed and chose to use neo anyway.
    func acceptNeo() {
        guard let n = neoChanged else { return }
        browse(true, in: n.chat, accept: n.accept)
    }

    /// The place chip under the box: never "Local" while the chat can reach the internet.
    func privacy(of chat: UInt64) -> (text: String, open: Bool) {
        if downloading(in: chat) { return ("Downloading packages", false) }
        return browsing(chat) ? ("Browser on", true) : ("Local", false)
    }
}

/// `+`: files in Recents, and the Browser switch in a chat that exists.
struct PlusMenu: View {
    @Bindable var model: AppModel
    let attach: () -> Void

    var body: some View {
        let chat: UInt64? = if case .chat(let id) = model.screen { id } else { nil }
        if chat != nil || model.hereProject == nil {
            Menu {
                if model.hereProject == nil {  // Recents: files come from the Mac's file window (F6)
                    Button("Attach Files…", action: attach)
                }
                if let chat {
                    Toggle(isOn: Binding(get: { model.browsing(chat) }, set: { model.browse($0, in: chat) })) {
                        Text("Browser")
                        Text("Lets this chat use websites. The model reads the chat again")
                    }
                }
            } label: {
                Image(systemName: "plus")
            }
            .menuStyle(.button).buttonStyle(.plain).menuIndicator(.hidden).fixedSize()
            .foregroundStyle(Color(Look.quiet)).frame(height: 26)
            .help("Files and Browser").accessibilityLabel("Add files or turn on Browser")
        }
    }
}

/// "Browser" in the row under the box, only while it's on; a click turns it off.
struct PlaceChip: View {
    @Bindable var model: AppModel
    /// The chat, or nil on New, which starts local.
    let chat: UInt64?

    var body: some View {
        if let chat, model.browsing(chat) {
            Button {
                model.browse(false, in: chat)
            } label: {
                Label("Browser on", systemImage: "globe").foregroundStyle(Color(Look.amber))
            }
            .buttonStyle(.plain).help("Turn Browser off for this chat").accessibilityLabel("Browser is on. Turn it off")
        } else {
            let text = chat.map { model.privacy(of: $0).text } ?? "Local"
            Label(text, systemImage: "laptopcomputer").foregroundStyle(Color(Look.quiet))
                .help("Runs on this Mac; nothing leaves it").accessibilityLabel("\(text): runs on this Mac")
        }
    }
}

/// Above the box: what changed in neo, waiting for you; or that neo listens on your network.
struct BrowserNotes: View {
    @Bindable var model: AppModel
    let chat: UInt64

    var body: some View {
        if let n = model.neoChanged, n.chat == chat {
            VStack(alignment: .leading, spacing: 8) {
                Text(
                    "BrowserOS neo's tools changed since Localsmith was checked against them, so Browser is still off."
                )
                .zfont(.callout)
                Detail(text: n.changed.map { Approval.codes($0, strict: true) }.joined(separator: "\n")) {}
                HStack {
                    Spacer()
                    Button("Keep Off") { model.neoChanged = nil }.keyboardShortcut(.defaultAction)
                    Button("Use Anyway") { model.acceptNeo() }
                }
            }
            .padding(12).background(Color(Look.card), in: .rect(cornerRadius: 14))
        }
        if let w = model.browserWarnings[chat], model.browsing(chat) {
            HStack(alignment: .firstTextBaseline) {
                Text(w).zfont(.caption).foregroundStyle(Color(Look.amber)).frame(
                    maxWidth: .infinity, alignment: .leading)
                Button("Dismiss") { model.browserWarnings[chat] = nil }.buttonStyle(.plain).zfont(.caption)
                    .foregroundStyle(Color(Look.quiet))
            }
        }
    }
}

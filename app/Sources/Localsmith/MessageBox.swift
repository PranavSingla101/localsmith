import AppKit
import SwiftUI

/// The message box (UI.md section 7): one line growing to about 8. Return sends, Shift-Return adds
/// a line. While a task runs the button is Stop. `@` opens the file picker and attached files
/// show as tags above the text; files dropped from the project are attached too (F15).
struct MessageBox: View {
    @Bindable var model: AppModel
    let prompt: String
    /// The running task, if any.
    let stop: UInt64?
    @FocusState private var focused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            if let big = model.choosing {
                BigChoice(model: model, file: big)
            } else if !model.found.isEmpty {
                FilePicker(model: model)
            }
            if let tags = model.attached[model.screen], !tags.isEmpty {
                Tags(model: model, tags: tags)
            }
            line
        }
        .padding(.horizontal, 14).padding(.vertical, 10)
        .background(Color(Look.card), in: .rect(cornerRadius: 18))
        .dropDestination(for: URL.self) { urls, _ in model.drop(urls) }
        .onAppear { takeKeyboard() }
        .onChange(of: model.wantsBox) { takeKeyboard() }
        .onChange(of: draft.wrappedValue) { _, now in model.typed(now) }
    }

    /// Takes the keyboard when the app wants it here, then adds any letters typed in the sidebar
    /// after the text, not over it.
    private func takeKeyboard() {
        guard model.wantsBox else { return }
        model.wantsBox = false
        focused = true
        let keys = model.typedAhead
        model.typedAhead = ""
        guard !keys.isEmpty else { return }
        DispatchQueue.main.async {
            guard let editor = NSApp.keyWindow?.firstResponder as? NSTextView else { return }
            editor.moveToEndOfDocument(nil)
            editor.insertText(keys, replacementRange: editor.selectedRange())
        }
    }

    private var line: some View {
        let empty = draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        return HStack(alignment: .bottom, spacing: 8) {
            PlusMenu(model: model) { model.attachText(chooseFiles()) }
            TextField(prompt, text: draft, axis: .vertical)
                .textFieldStyle(.plain).lineLimit(1...8).focused($focused)
                .frame(minHeight: 26)  // the buttons' height, so one line sits in their middle
                .onKeyPress(.return, phases: .down) { press in
                    if press.modifiers.contains(.shift) {  // a new line at the cursor, as in Claude
                        NSApp.sendAction(#selector(NSTextView.insertNewlineIgnoringFieldEditor(_:)), to: nil, from: nil)
                        return .handled
                    }
                    if let first = model.found.first, model.choosing == nil {
                        model.pick(first)  // Return takes the picker's first answer
                        return .handled
                    }
                    model.send()  // while a task works, this steers it (F12)
                    return .handled
                }
                .accessibilityLabel("Message")
            if let stop {
                Button {
                    model.stop(message: stop)
                } label: {
                    Image(systemName: "stop.fill")
                }
                .buttonStyle(Round(on: true)).keyboardShortcut(.escape, modifiers: [])
                .help("Stop").accessibilityLabel("Stop")
            } else {
                Button {
                    model.send()
                } label: {
                    Image(systemName: "arrow.up")
                }
                .buttonStyle(Round(on: !empty)).disabled(empty)
                .help("Send").accessibilityLabel("Send")
            }
        }
    }

    private var draft: Binding<String> {
        Binding(get: { model.drafts[model.screen] ?? "" }, set: { model.drafts[model.screen] = $0 })
    }
}

/// The Mac's file window, for text files to attach in Recents.
@MainActor private func chooseFiles() -> [URL] {
    let panel = NSOpenPanel()
    (panel.canChooseFiles, panel.canChooseDirectories, panel.allowsMultipleSelection) = (true, false, true)
    panel.prompt = "Attach"
    return panel.runModal() == .OK ? panel.urls : []
}

/// Send and Stop: grey until there's something to send, then white.
private struct Round: ButtonStyle {
    let on: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.zfont(size: 12, weight: .bold).frame(width: 26, height: 26)
            .foregroundStyle(Color(on ? Look.onButton : Look.quiet))
            .background(Color(on ? Look.button : Look.hover), in: .circle)
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

/// The `@` picker: up to 8 answers, newest and closest first. A secret is marked: it asks first.
private struct FilePicker: View {
    @Bindable var model: AppModel

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            ForEach(model.found.prefix(8), id: \.path) { f in
                Button {
                    model.pick(f)
                } label: {
                    HStack(spacing: 6) {
                        Image(systemName: f.folder ? "folder" : "doc.text")
                        Text(f.path).lineLimit(1).truncationMode(.head)
                        if f.secret { Text("secret · asks first").foregroundStyle(Color(Look.quiet)) }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading).contentShape(.rect)
                }
                .buttonStyle(.plain).accessibilityLabel("Attach \(f.path)")
            }
        }
        .zfont(size: 12)
    }
}

/// A file over about 4,000 tokens: attach all of it, or type the lines you want.
private struct BigChoice: View {
    @Bindable var model: AppModel
    let file: Found

    var body: some View {
        HStack(spacing: 8) {
            Text("\(file.path) is about \(file.size / 4 / 1000)k tokens.").foregroundStyle(Color(Look.quiet))
            Button("All") { model.pick(file, all: true) }
            Button("Part") { model.pick(file, all: false) }.help("Type the lines, as :20-60")
        }
        .zfont(size: 12)
    }
}

/// What the message will carry; × takes one off.
private struct Tags: View {
    @Bindable var model: AppModel
    let tags: [Attach]

    var body: some View {
        ScrollView(.horizontal, showsIndicators: false) {
            HStack(spacing: 6) {
                ForEach(tags, id: \.self) { a in
                    HStack(spacing: 4) {
                        Text(label(a)).lineLimit(1)
                        Button {
                            model.unattach(a)
                        } label: {
                            Image(systemName: "xmark")
                        }
                        .buttonStyle(.plain).accessibilityLabel("Remove \(a.path)")
                    }
                    .zfont(size: 11).padding(.horizontal, 8).padding(.vertical, 3)
                    .background(Color(Look.hover), in: .capsule)
                }
            }
        }
    }

    private func label(_ a: Attach) -> String {
        guard let from = a.from else { return a.path }
        let to = a.to ?? from
        return to == from ? "\(a.path):\(from)" : "\(a.path):\(from)-\(to)"
    }
}

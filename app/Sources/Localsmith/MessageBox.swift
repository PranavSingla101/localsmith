import SwiftUI

/// The message box (UI.md section 7): one line growing to about 8. Return sends, Shift-Return adds
/// a line. While a task runs the button is Stop.
struct MessageBox: View {
    @Bindable var model: AppModel
    let prompt: String
    /// The running task, if any.
    let stop: UInt64?
    @FocusState private var focused: Bool

    var body: some View {
        let empty = draft.wrappedValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        HStack(alignment: .bottom, spacing: 8) {
            TextField(prompt, text: draft, axis: .vertical)
                .textFieldStyle(.plain).lineLimit(1...8).focused($focused)
                .onKeyPress(.return, phases: .down) { press in
                    if press.modifiers.contains(.shift) { return .ignored }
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
        .padding(.horizontal, 14).padding(.vertical, 10)
        .background(Color(Look.card), in: .rect(cornerRadius: 18))
        .onAppear { focused = true }
    }

    private var draft: Binding<String> {
        Binding(get: { model.drafts[model.screen] ?? "" }, set: { model.drafts[model.screen] = $0 })
    }
}

/// Send and Stop: grey until there's something to send, then white.
private struct Round: ButtonStyle {
    let on: Bool

    func makeBody(configuration: Configuration) -> some View {
        configuration.label.font(.system(size: 12, weight: .bold)).frame(width: 26, height: 26)
            .foregroundStyle(Color(on ? Look.onButton : Look.quiet))
            .background(Color(on ? Look.button : Look.hover), in: .circle)
            .opacity(configuration.isPressed ? 0.7 : 1)
    }
}

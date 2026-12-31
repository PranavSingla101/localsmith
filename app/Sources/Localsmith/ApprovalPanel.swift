import AppKit
import SwiftUI

/// The approval panel (GUARDRAILS section 11, UI.md): docked above the message box, outside the
/// scrolling chat, so nothing the model writes can imitate, move or cover it. Plain text only.
///
///     Run make test               Deny  [Allow|⌄]
///     deletes files                                  ← the risk, in red
///
/// Deny is the default button. Allow wakes after 0.8 s, and only once long text is read to the end.
struct ApprovalPanel: View {
    @Bindable var model: AppModel
    let chat: UInt64
    let card: Approval
    @State private var awake = false

    var body: some View {
        let ready = awake && card.readToEnd
        Group {
            if let install = card.install {
                InstallCard(model: model, chat: chat, card: card, install: install, ready: ready)
            } else {
                approval(ready)
            }
        }
        .padding(12)
        .background(Color(Look.card), in: .rect(cornerRadius: 14))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.accentColor, lineWidth: 1))
        .onKeyPress(.escape) {
            model.press(.escape, in: chat)
            return .handled
        }
        .onKeyPress(.return, phases: .down) { press in
            model.press(press.modifiers.contains(.command) ? .commandReturn : .returnKey, in: chat)
            return .handled
        }
        .task(id: card.ask.approval) {
            awake = false
            try? await Task.sleep(for: .seconds(Approval.delay))
            awake = true
        }
    }

    private func approval(_ ready: Bool) -> some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(card.what).zfont(.body, design: .monospaced).fixedSize(horizontal: false, vertical: true)
                    .textSelection(.enabled).frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityLabel("Approval: \(card.what)")
                if card.isPlan {
                    Button("Keep Planning") { model.answer(.deny, in: chat) }
                        .keyboardShortcut(.defaultAction).accessibilityHint("Stays in Plan mode; say what to change")
                    Button("Approve in Manual") { model.answer(.manual, in: chat) }.disabled(!ready)
                        .accessibilityHint("Goes on; every change asks you")
                    Button("Approve in Accept Edits") { model.answer(.acceptEdits, in: chat) }.disabled(!ready)
                        .accessibilityHint("Goes on; file edits happen without asking")
                } else {
                    Button("Deny") { model.answer(.deny, in: chat) }
                        .keyboardShortcut(.defaultAction).accessibilityHint("Denies this action")
                    allow.disabled(!ready)
                }
            }
            if let risk = card.risk {
                Text(risk).zfont(.callout).foregroundStyle(.red).accessibilityLabel("Risk: \(risk)")
            }
            if let detail = card.detail {
                Detail(text: detail, diff: card.isDiff) { model.readToEnd(in: chat) }
                if !card.readToEnd {
                    Text("Scroll to the end to allow").zfont(.caption).foregroundStyle(Color(Look.quiet))
                }
            }
        }
    }

    @ViewBuilder private var allow: some View {
        if card.offersAlways {
            Menu {
                Button("Allow once") { model.answer(.allow, in: chat) }
                Button("Always allow") { model.answer(.always, in: chat) }
            } label: {
                Text("Allow")
            } primaryAction: {
                model.answer(.allow, in: chat)
            }
            .fixedSize().accessibilityHint("Allow once, or always allow this exact command")
        } else if let site = card.site {
            Menu {
                Button("Allow once") { model.answer(.allow, in: chat) }
                Button("Allow clicks on \(site) in this chat") { model.answer(.site, in: chat) }
            } label: {
                Text("Allow")
            } primaryAction: {
                model.answer(.allow, in: chat)
            }
            .fixedSize().accessibilityHint("Allow once, or ordinary clicks on this site for this chat")
        } else {
            Button("Allow") { model.answer(.allow, in: chat) }
        }
    }
}

/// The long part, such as a diff. A short one is as tall as its lines: two lines left most of the
/// card empty (31 Dec). One that must be read to its end is built lazily, so its last line appears
/// only when you scroll to it.
struct Detail: View {
    let text: String
    /// Its lines are marked `-` and `+`, so they're red and green.
    var diff = false
    let reachedEnd: () -> Void
    static let tallest: CGFloat = 180

    var body: some View {
        let lines = Detail.lines(text)
        Group {
            if Approval.lines(text) > Approval.longLines {
                ScrollView {
                    LazyVStack(alignment: .leading, spacing: 0) {
                        drawn(lines)
                        Color.clear.frame(height: 1).onAppear(perform: reachedEnd)
                    }
                }
                .frame(maxHeight: Detail.tallest)
            } else {
                AtMost(height: Detail.tallest) {
                    ViewThatFits(in: .vertical) {
                        VStack(alignment: .leading, spacing: 0) { drawn(lines) }
                        ScrollView { VStack(alignment: .leading, spacing: 0) { drawn(lines) } }
                    }
                }
            }
        }
        .textSelection(.enabled).accessibilityLabel("Details, \(lines.count) lines")
    }

    private func drawn(_ lines: [(Int, String)]) -> some View {
        ForEach(lines, id: \.0) { _, line in
            let colour = Detail.colour(line, diff: diff)
            Text(line.isEmpty ? " " : line).zfont(.caption, design: .monospaced)
                .foregroundStyle(colour.map { Color($0) } ?? .primary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(colour.map { Color($0).opacity(0.1) } ?? .clear)
        }
    }

    /// Its lines, numbered. The newline that ends the last one isn't a line of its own.
    static func lines(_ text: String) -> [(Int, String)] {
        let all = text.split(separator: "\n", omittingEmptySubsequences: false).map(String.init)
        return Array((all.count > 1 && all.last == "" ? all.dropLast() : all[...]).enumerated())
    }

    /// Red for a line taken out and green for one put in; the mark itself stays, so colour is
    /// never the only sign.
    static func colour(_ line: String, diff: Bool) -> NSColor? {
        guard diff else { return nil }
        return line.hasPrefix("+") ? Look.green : line.hasPrefix("-") ? Look.red : nil
    }
}

/// As tall as what's in it, up to `height`. A frame with a greatest height takes all of it.
struct AtMost: Layout {
    let height: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let room = ProposedViewSize(width: proposal.width, height: min(proposal.height ?? height, height))
        return subviews.first?.sizeThatFits(room) ?? .zero
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        subviews.first?.place(at: bounds.origin, proposal: ProposedViewSize(bounds.size))
    }
}

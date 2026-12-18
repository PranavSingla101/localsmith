import SwiftUI

/// "Undo to here" on one of your messages, or "Undo the undo" on an undo's divider: what the
/// core says would change, shown before anything does (F13; GUARDRAILS section 17).
struct Undoing: Equatable, Identifiable {
    let chat: UInt64
    let message: UInt64
    let items: [UndoItem]
    /// Files you edited since that you chose to restore anyway. None is chosen at first.
    var take: Set<String> = []

    var id: UInt64 { message }
    /// What Undo would change now: every file but conflicts you didn't choose and lost copies.
    var changing: [UndoItem] { items.filter { !$0.gone && (!$0.conflict || take.contains($0.path)) } }

    static func line(_ i: UndoItem) -> String {
        switch i.change {
        case .restore: "Put back \(i.path) as it was"
        case .remove: "Move \(i.path) to the Trash (the agent made it)"
        case .recreate: "Bring back \(i.path) (the agent deleted it)"
        }
    }
}

extension AppModel {
    /// Asks the core what undoing to `message` would change. Nothing changes yet.
    func previewUndo(chat: UInt64, message: UInt64) {
        ask(.undoPreview(message: message)) { [weak self] r in
            guard case .undo(let items) = r else { return }
            self?.undoing = Undoing(chat: chat, message: message, items: items)
        }
    }

    /// Undo: the current versions are saved under a divider first, so it can be undone too.
    func applyUndo() {
        guard let u = undoing else { return }
        undoing = nil
        ask(.undoApply(message: u.message, take: u.take.sorted())) { [weak self] r in
            guard case .undone(_, let restored, let skipped) = r else { return }
            let left = skipped.isEmpty ? "" : "; left alone: \(skipped.joined(separator: ", "))"
            self?.announce("Undid \(restored) \(restored == 1 ? "file" : "files")\(left)")
            self?.reload(u.chat, clearing: u.message)
        }
    }
}

/// The preview: each file and what happens to it. Files you edited since are left alone unless
/// you tick them; files whose copy is gone can't come back.
struct UndoSheet: View {
    let model: AppModel
    @State var undoing: Undoing

    init(model: AppModel, undoing: Undoing) {
        self.model = model
        _undoing = State(initialValue: undoing)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text("Undo to here").zfont(.headline)
            if undoing.items.isEmpty {
                Text("No files changed after this message.")
            }
            ForEach(undoing.items) { item in row(item) }
            Text("Commands and websites can't be undone. Your current files are kept, so you can undo this too.")
                .zfont(.caption).foregroundStyle(Color(Look.quiet))
            HStack {
                Spacer()
                Button("Cancel", role: .cancel) { model.undoing = nil }.keyboardShortcut(.cancelAction)
                Button("Undo \(undoing.changing.count) \(undoing.changing.count == 1 ? "file" : "files")") {
                    model.undoing = undoing
                    model.applyUndo()
                }
                .keyboardShortcut(.defaultAction).disabled(undoing.changing.isEmpty)
            }
        }
        .padding(20).frame(width: 520)
    }

    @ViewBuilder private func row(_ item: UndoItem) -> some View {
        if item.gone {
            Text("\(item.path): its copy is gone (copies are kept 24 hours)").foregroundStyle(Color(Look.quiet))
        } else if item.conflict {
            Toggle(isOn: chosen(item.path)) {
                VStack(alignment: .leading) {
                    Text(Undoing.line(item))
                    Text("You edited it since. Ticking this replaces your edits.").zfont(.caption)
                        .foregroundStyle(Color(Look.red))
                }
            }
        } else {
            Text(Undoing.line(item))
        }
    }

    private func chosen(_ path: String) -> Binding<Bool> {
        Binding(
            get: { undoing.take.contains(path) },
            set: { on in
                if on { undoing.take.insert(path) } else { undoing.take.remove(path) }
            })
    }
}

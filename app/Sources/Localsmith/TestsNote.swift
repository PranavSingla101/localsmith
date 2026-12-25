import SwiftUI

/// Tests the latest task changed while its check passed (GUARDRAILS section 16): Allow keeps
/// them, Deny puts them back and runs the check again. Drawn by the app, above the message box.
extension AppModel {
    /// What waits for your answer: the message that began the task, and its changed tests.
    func testsToAnswer(_ chat: UInt64) -> (message: UInt64, tests: [String])? {
        guard activeTask(in: chat) == nil, let last = messages[chat]?.last(where: { $0.role == .user }),
            let c = last.evidence?.check, c.end == .passed, !c.stale, c.kept == nil, !c.tests.isEmpty
        else { return nil }
        return (last.message, c.tests)
    }

    /// The core refuses an answer whose result no longer counts; the chat is read again either way,
    /// so the line shows what's true now.
    func answerTests(_ chat: UInt64, keep: Bool) {
        guard let (message, _) = testsToAnswer(chat), let project = chats.first(where: { $0.chat == chat })?.project,
            testing[project] == nil
        else { return }
        if !keep { testing[project] = "running" }
        let ended: @MainActor (Problem?) -> Void = { [weak self] p in
            if !keep { self?.testing[project] = nil }
            if let p { self?.problem = p.text }
            self?.reload(chat, clearing: message)
        }
        ask(.testsAnswer(message: message, keep: keep), failed: { ended($0) }, then: { _ in ended(nil) })
    }
}

struct TestsNote: View {
    let model: AppModel
    let chat: UInt64

    var body: some View {
        if let (_, tests) = model.testsToAnswer(chat) {
            let project = model.chats.first { $0.chat == chat }?.project
            let busy = project.flatMap { model.testing[$0] } != nil
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                VStack(alignment: .leading, spacing: 2) {
                    Text("The check passed, but the agent changed tests").zfont(.callout, weight: .semibold)
                    ForEach(tests, id: \.self) { t in
                        Text(Approval.codes(t, strict: false)).zfont(.callout, design: .monospaced)
                            .foregroundStyle(Color(Look.quiet)).textSelection(.enabled)
                    }
                }
                Spacer()
                if busy {
                    ProgressView().controlSize(.small)
                    Text("Checking").zfont(.callout).foregroundStyle(Color(Look.quiet))
                } else {
                    Button("Deny") { model.answerTests(chat, keep: false) }
                        .help("Puts these files back as they were, then runs the check again")
                    Button("Allow") { model.answerTests(chat, keep: true) }.help("Keeps these changes")
                }
            }
            .padding(10).background(RoundedRectangle(cornerRadius: 8).fill(Color(Look.card)))
            .accessibilityElement(children: .contain)
        }
    }
}

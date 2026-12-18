import SwiftUI

/// Summarising (F18, ARCHITECTURE section 6): the core summarises a chat's older messages for
/// the model before its next step. Offered here at 80% full; at 90% it happens by itself.
extension AppModel {
    /// Asks for a summary before the chat's next step: the running one, or when you next send.
    func summarise(_ chat: UInt64) {
        summariseAsked.insert(chat)
        let refused: @MainActor (Problem) -> Void = { [weak self] p in
            self?.summariseAsked.remove(chat)
            self?.problem = p.text
        }
        ask(.chatSummarise(chat: chat), failed: refused, then: { _ in })
    }

    /// How full the chat is, 0 to 1, from the core's last count.
    func fullness(_ chat: UInt64) -> Double {
        guard let c = context[chat], c.limit > 0 else { return 0 }
        return Double(c.used) / Double(c.limit)
    }

    /// The offer shows from 80% until you summarise or close it.
    func offersSummary(_ chat: UInt64) -> Bool {
        fullness(chat) >= 0.8 && !summariseAsked.contains(chat) && !summaryDeclined.contains(chat)
    }
}

/// The line above the message box: the offer, or what happens next once asked.
struct SummaryOffer: View {
    @Bindable var model: AppModel
    let chat: UInt64

    var body: some View {
        if model.summariseAsked.contains(chat) {
            Text("Older messages will be summarised before the next step.")
                .zfont(.caption).foregroundStyle(Color(Look.quiet)).frame(maxWidth: .infinity, alignment: .leading)
        } else if model.offersSummary(chat) {
            HStack {
                Text("This chat is \(Int((model.fullness(chat) * 100).rounded()))% full. Summarise older messages?")
                    .zfont(.callout)
                Spacer()
                Button("Summarise") { model.summarise(chat) }
                Button("Not now") { model.summaryDeclined.insert(chat) }.buttonStyle(.plain)
                    .foregroundStyle(Color(Look.quiet))
            }
            .accessibilityElement(children: .contain)
            .help("The model gets a summary instead; you still see every message. At 90% it happens by itself.")
        }
    }
}

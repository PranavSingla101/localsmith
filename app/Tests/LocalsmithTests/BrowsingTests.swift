import Foundation
import Testing

@testable import Localsmith

/// A core whose Browser switch answers as told; the chat list then says what's on.
private final class Core: Asking {
    var asked: [Ask] = []
    var on = false
    var says = Browsing(on: true, changed: [], accept: nil, warning: nil)

    func ask(_ ask: Ask, done: @escaping CoreLink.Done) {
        asked.append(ask)
        switch ask {
        case .chatBrowse(_, let want, let accept):
            let answer =
                want && (says.accept == nil || accept == says.accept)
                ? Browsing(on: true, changed: [], accept: nil, warning: says.warning)
                : want ? says : Browsing(on: false, changed: [], accept: nil, warning: nil)
            on = answer.on
            done(.success(.browsing(answer)))
        case .chatList:
            let chat = ChatSummary(chat: 5, title: "a", model: "m", effort: nil, state: .done, updated: 1, browser: on)
            done(.success(.chats([chat])))
        default: done(.success(.done))
        }
    }
}

@MainActor private func opened(_ core: Core) -> AppModel {
    let m = AppModel(link: core)
    m.refresh()
    m.open(.chat(5))
    return m
}

@MainActor @Test func theLabelNeverSaysPrivateWhileBrowserIsOn() {
    let core = Core()
    let m = opened(core)
    #expect(m.privacy(of: 5) == ("This Mac · Private", false))
    m.browse(true, in: 5)
    #expect(m.browsing(5) && m.privacy(of: 5) == ("This Mac · Browser on", true))
    m.browse(false, in: 5)
    #expect(!m.browsing(5) && m.privacy(of: 5) == ("This Mac · Private", false))
}

@MainActor @Test func changedToolsKeepBrowserOffUntilYouAcceptExactlyThose() {
    let core = Core()
    core.says = Browsing(on: false, changed: ["act: new argument `x`"], accept: "9f2c", warning: nil)
    let m = opened(core)
    m.browse(true, in: 5)
    #expect(!m.browsing(5) && m.neoChanged == NeoChanged(chat: 5, changed: ["act: new argument `x`"], accept: "9f2c"))
    #expect(core.asked.contains(.chatBrowse(chat: 5, on: true, accept: nil)), "nothing is accepted unseen")
    m.acceptNeo()
    #expect(core.asked.contains(.chatBrowse(chat: 5, on: true, accept: "9f2c")))
    #expect(m.browsing(5) && m.neoChanged == nil)
}

@MainActor @Test func theNetworkWarningStaysWithItsChatUntilBrowserIsOff() {
    let core = Core()
    core.says = Browsing(on: true, changed: [], accept: nil, warning: "neo listens on your network")
    let m = opened(core)
    m.browse(true, in: 5)
    #expect(m.browserWarnings == [5: "neo listens on your network"])
    m.browse(false, in: 5)
    #expect(m.browserWarnings.isEmpty)
}

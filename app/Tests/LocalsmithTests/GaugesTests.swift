import Testing

@testable import Localsmith

private let gb: UInt64 = 1 << 30

private func mem(free: UInt64, engine: UInt64, pressure: Pressure = .normal, growing: Bool = false) -> MemoryEvent {
    MemoryEvent(pressure: pressure, free: free, swap: 2 * gb, engine: engine, swapGrowing: growing)
}

private func chat(_ s: TaskState) -> ChatSummary {
    ChatSummary(chat: 1, title: "t", model: "m", effort: nil, state: s, updated: 1)
}

@Test func theCardSaysUsedOfTotalWithTheModelApart() {
    let r = RamFacts(mem(free: 13 * gb, engine: 8 * gb), total: 32 * gb, chats: [])
    #expect(r.summary == "19 of 32 GB")
    #expect(r.shares.model == 0.25)
    #expect(abs(r.shares.other - 11.0 / 32) < 1e-9)
    #expect(r.tone == .normal)
    #expect(RamFacts.gb(gb * 3 / 2) == "1.5")
}

@Test func theCardFollowsMemoryPressure() {
    #expect(RamFacts(mem(free: gb, engine: 0, pressure: .warn), total: 32 * gb, chats: []).tone == .amber)
    #expect(RamFacts(mem(free: gb, engine: 0, pressure: .critical), total: 32 * gb, chats: []).tone == .red)
}

@Test func theDotShowsNeedsYouFirstThenWorking() {
    let m = mem(free: gb, engine: 0)
    #expect(RamFacts(m, total: 32 * gb, chats: [chat(.done)]).dot == .idle)
    #expect(RamFacts(m, total: 32 * gb, chats: [chat(.working)]).dot == .working)
    #expect(RamFacts(m, total: 32 * gb, chats: [chat(.working), chat(.waiting)]).dot == .needsYou)
}

@Test func oddNumbersNeverCrash() {
    let r = RamFacts(mem(free: 64 * gb, engine: 99 * gb), total: 32 * gb, chats: [])
    #expect(r.used == 0 && r.model == 0)
    #expect(RamFacts(mem(free: 0, engine: 0), total: 0, chats: []).shares == (0, 0))
}

private func ring(_ used: UInt32, _ limit: UInt32 = 32768, estimated: Bool = false) -> RingFacts {
    RingFacts(
        ContextEvent(
            chat: 1, used: used, limit: limit, estimated: estimated,
            parts: ContextParts(app: 1300, notes: 0, messages: used - 1300, files: 0, output: 0)))
}

@Test func theRingTurnsAmberAt70AndRedAt90() {
    #expect(ring(11200).tone == .blue)
    #expect(ring(22938).tone == .amber)  // 70% of 32,768 is 22,937.6
    #expect(ring(29492).tone == .red)
    #expect(ring(40000).share == 1)
}

@Test func theRingListsItsPartsAndWhatIsFree() {
    let r = ring(11200, estimated: true)
    #expect(r.summary == "11.2k of 32k tokens, estimated")
    #expect(r.parts.map(\.0) == ["App and tools", "Messages", "Free"])
    #expect(r.parts.map(\.1) == [1300, 9900, 21568])
    #expect(RingFacts.k(32000) == "32k")
    #expect(RingFacts.k(812) == "812")
}

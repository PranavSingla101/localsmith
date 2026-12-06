import Testing

@testable import Localsmith

private func msg(_ id: UInt64, _ role: Role, _ text: String, _ state: TaskState = .done, model: String? = nil)
    -> Message
{
    Message(message: id, role: role, text: text, thinking: nil, state: state, model: model, time: id)
}

@Test func aDividerShowsWhereTheModelChanged() {
    let rows = ChatRow.build(
        [
            msg(1, .user, "a"), msg(2, .assistant, "b", model: "g"),
            msg(3, .user, "c"), msg(4, .assistant, "d", model: "i"),
            msg(5, .user, "e"), msg(6, .assistant, "f", model: "i"),
        ], live: [:], names: ["i": "Inkling"])
    #expect(
        rows.filter { if case .divider = $0 { true } else { false } } == [.divider(id: 4, text: "Switched to Inkling")])
    #expect(rows.count == 7)
}

@Test func aStreamingReplyShowsUnderYourMessage() {
    let live = [UInt64(1): AppModel.Live(text: "Hel", thinking: "")]
    let rows = ChatRow.build([msg(1, .user, "hi", .working)], live: live, names: [:])
    #expect(rows == [.you(id: 1, text: "hi"), .agent(id: 1, text: "Hel", thinking: nil)])
}

@Test func eachStateSaysWhatIsHappening() {
    func line(_ s: TaskState, _ l: AppModel.Live? = nil) -> ChatRow? {
        ChatRow.build([msg(1, .user, "hi", s)], live: l.map { [1: $0] } ?? [:], names: [:]).last
    }
    #expect(line(.queued) == .state(id: 1, text: "Waiting for the model", problem: false))
    #expect(line(.loading) == .state(id: 1, text: "Loading the model…", problem: false))
    #expect(line(.working) == .state(id: 1, text: "Reading…", problem: false))
    #expect(line(.working, .init(text: "", thinking: "x")) == .state(id: 1, text: "Thinking…", problem: false))
    #expect(line(.failed) == .state(id: 1, text: "Failed", problem: true))
    #expect(line(.done) == .you(id: 1, text: "hi"))
}

@Test func aSavedReplyIsNotShownTwice() {
    let live = [UInt64(1): AppModel.Live(text: "Hello", thinking: "")]
    let rows = ChatRow.build([msg(1, .user, "hi"), msg(2, .assistant, "Hello", model: "g")], live: live, names: [:])
    #expect(rows.count == 2)
}

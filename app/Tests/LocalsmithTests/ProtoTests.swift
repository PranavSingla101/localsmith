import Foundation
import Testing

@testable import Localsmith

// The app's side of samples/messages.json; core/src/proto.rs tests the same file.

private func samples() -> [String: Any] {
    let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    let data = try! Data(contentsOf: root.appendingPathComponent("samples/messages.json"))
    return try! JSONSerialization.jsonObject(with: data) as! [String: Any]
}

private func part(_ name: String) -> [[String: Any]] { samples()[name] as! [[String: Any]] }

private func data(_ object: Any) -> Data { try! JSONSerialization.data(withJSONObject: object) }

private func json<T: Encodable>(_ value: T) -> Any {
    try! JSONSerialization.jsonObject(with: Proto.encoder.encode(value), options: .fragmentsAllowed)
}

private func same(_ a: Any, _ b: Any) -> Bool { NSDictionary(dictionary: ["v": a]).isEqual(to: ["v": b]) }

/// The Swift ask a sample line describes, built by hand from its fields.
private func ask(_ f: [String: Any]) -> Ask? {
    let n = { (k: String) in (f[k] as? NSNumber)?.uint64Value }
    let s = { (k: String) in f[k] as? String }
    let e = { (k: String) in s(k).flatMap(Effort.init(rawValue:)) }
    switch f["ask"] as? String {
    case "chat.list": return .chatList
    case "chat.create":
        let mode = s("mode").flatMap(ChatMode.init(rawValue:))
        return .chatCreate(
            text: s("text")!, model: s("model"), effort: e("effort"), project: n("project"), mode: mode,
            files: files(f), anyway: f["anyway"] as? Bool ?? false)
    case "chat.send":
        return .chatSend(chat: n("chat")!, text: s("text")!, files: files(f), anyway: f["anyway"] as? Bool ?? false)
    case "files.find": return .filesFind(project: n("project")!, text: s("text")!)
    case "files.list": return .filesList(project: n("project")!, path: s("path")!, chat: n("chat"))
    case "files.read": return .filesRead(project: n("project")!, path: s("path")!)
    case "chat.open": return .chatOpen(chat: n("chat")!, before: n("before"))
    case "chat.set":
        let mode = s("mode").flatMap(ChatMode.init(rawValue:))
        return .chatSet(
            chat: n("chat")!, title: s("title"), model: s("model"), effort: e("effort"), mode: mode,
            project: n("project"), anyway: f["anyway"] as? Bool ?? false)
    case "chat.delete": return .chatDelete(chat: n("chat")!)
    case "chat.summarise": return .chatSummarise(chat: n("chat")!)
    case "chat.browse": return .chatBrowse(chat: n("chat")!, on: f["on"] as! Bool, accept: s("accept"))
    case "install.check":
        let list = (f["packages"] as! [[String: String]]).map {
            InstallPackage(name: $0["name"]!, version: $0["version"]!)
        }
        return .installCheck(tool: s("tool")!, packages: list)
    case "chat.export": return .chatExport(chat: n("chat")!, path: s("path")!)
    case "task.stop": return f["all"] as? Bool == true ? .taskStopAll : .taskStop(message: n("message")!)
    case "task.steer": return .taskSteer(chat: n("chat")!, text: s("text")!, steer: n("steer"))
    case "task.unsteer": return .taskUnsteer(steer: n("steer")!)
    case "model.list": return .modelList
    case "model.fit": return s("model").map { .modelFit(model: $0) }
    case "mission.get": return .missionGet(saved: f["saved"] as? Bool ?? false)
    case "mission.hide": return .missionHide(key: s("key")!, until: n("until"))
    case "project.check": return .projectCheck(project: n("project")!)
    case "model.unload": return .modelUnload
    case "memory.watch": return .memoryWatch(on: f["on"] as! Bool)
    case "settings.get": return .settingsGet
    case "settings.set": return .settingsSet(key: s("key")!, value: s("value")!)
    case "log.get": return .logGet(before: n("before"))
    case "data.delete": return .dataDelete
    case "data.get": return .dataGet
    case "log.clear": return .logClear
    case "project.add":
        return .projectAdd(path: s("path")!, save: f["save"] as? Bool, notes: s("notes"), again: n("again"))
    case "project.set" where f["env"] is Bool:
        return .projectEnv(project: n("project")!, on: f["env"] as! Bool)
    case "project.set" where f["env_confirm"] != nil: return .projectEnvConfirm(project: n("project")!)
    case "project.set" where f["forget"] != nil: return .projectForget(project: n("project")!, command: s("forget")!)
    case "project.set":
        return .projectSet(
            project: n("project")!, name: s("name"), notes: s("notes"), secrets: f["secrets"] as? [String],
            check: s("check"))
    case "tests.answer": return (f["keep"] as? Bool).map { .testsAnswer(message: n("message")!, keep: $0) }
    case "project.remove": return .projectRemove(project: n("project")!)
    case "undo.preview": return .undoPreview(message: n("message")!)
    case "undo.apply": return .undoApply(message: n("message")!, take: f["take"] as! [String])
    case "answer":
        return .answer(approval: s("approval")!, fingerprint: s("fingerprint")!, say: Choice(rawValue: s("say")!)!)
    default: return nil
    }
}

private func files(_ f: [String: Any]) -> [Attach]? {
    (f["files"] as? [[String: Any]])?.map {
        Attach(
            path: $0["path"] as! String, from: ($0["from"] as? NSNumber)?.uint32Value,
            to: ($0["to"] as? NSNumber)?.uint32Value, text: $0["text"] as? String)
    }
}

/// Any ask with the given name, to say what an answer was for.
private func anyAsk(_ name: String) -> Ask {
    let all: [Ask] = [
        .chatList, .chatCreate(text: ""), .chatSend(chat: 0, text: ""), .chatOpen(chat: 0), .chatSet(chat: 0),
        .chatDelete(chat: 0), .chatExport(chat: 0, path: ""), .chatSummarise(chat: 0), .taskStopAll, .modelList,
        .modelUnload, .modelFit(model: ""),
        .memoryWatch(on: true),
        .settingsGet, .settingsSet(key: "", value: ""), .logGet(), .logClear, .dataDelete, .dataGet,
        .answer(approval: "", fingerprint: "", say: .deny), .projectAdd(path: ""), .projectSet(project: 0),
        .testsAnswer(message: 0, keep: true),
        .projectRemove(project: 0), .undoPreview(message: 0), .undoApply(message: 0, take: []),
        .taskSteer(chat: 0, text: ""), .taskUnsteer(steer: 0), .filesFind(project: 0, text: ""),
        .filesList(project: 0, path: ""), .filesRead(project: 0, path: ""), .installCheck(tool: "", packages: []),
        .missionGet(), .missionHide(key: ""), .projectCheck(project: 0), .chatBrowse(chat: 0, on: false),
    ]
    return all.first { $0.name == name }!
}

private func replyJSON(_ r: Reply) -> Any {
    switch r {
    case .chats(let c, let p): ["chats": json(c), "projects": json(p)]
    case .project(let p, let look):
        p.map { ["project": json($0), "look": json(look)] } ?? ["look": json(look)]
    case .created(let chat, let message): ["chat": chat, "message": message]
    case .sent(let message): ["message": message]
    case .messages(let m, let more, let tasks): ["messages": json(m), "more": more, "tasks": json(tasks)]
    case .models(let m): ["models": json(m)]
    case .fit(let f): json(f)
    case .settings(let s): ["settings": s]
    case .log(let l, let more): ["entries": json(l), "more": more]
    case .data(let d): json(d)
    case .undo(let items): ["items": json(items)]
    case .undone(let divider, let restored, let skipped):
        ["divider": divider, "restored": restored, "skipped": skipped]
    case .steered(let steer): ["steer": steer]
    case .found(let f): ["files": json(f)]
    case .listed(let e, let more): ["entries": json(e), "more": more]
    case .opened(let content, let size): ["content": content, "size": size]
    case .checked(let f): ["facts": json(f)]
    case .browsing(let b): json(b)
    case .mission(let m): json(m)
    case .tests(let t): json(t)
    case .done: [String: Any]()
    }
}

private func eventJSON(_ e: Event) -> Any {
    let (kind, body): (String, Any) =
        switch e {
        case .text(let x): ("text", json(x))
        case .task(let x): ("task", json(x))
        case .model(let x): ("model", json(x))
        case .memory(let x): ("memory", json(x))
        case .context(let x): ("context", json(x))
        case .error(let x): ("error", json(x))
        case .ask(let x): ("ask", json(x))
        case .ended(let x): ("ended", json(x))
        case .step(let x): ("step", json(x))
        case .steer(let x): ("steer", json(x))
        case .tasks(let x): ("tasks", json(x))
        case .mission(let x): ("mission", json(x))
        case .testing(let x): ("testing", json(x))
        case .unknown(let k): (k, [String: Any]())
        }
    var d = body as! [String: Any]
    d["event"] = kind
    return d
}

@Test func sampleAsksEncodeExactlyAsTheCoreExpects() throws {
    let ok = part("asks").filter { $0["expect"] as? String == "ok" }
    #expect(ok.count >= 20)
    var names = Set<String>()
    for s in ok {
        let line = s["line"] as! [String: Any]
        let request = Request(id: (line["id"] as! NSNumber).uint64Value, ask: try #require(ask(line)))
        let back = try JSONSerialization.jsonObject(with: try #require(try request.line()))
        #expect(same(back, line), "\(line)")
        names.insert(request.ask.name)
    }
    #expect(names.count == 36, "every ask so far has a sample")
}

@Test func sampleAnswersReadAsTheirAsk() throws {
    for s in part("answers") {
        let line = s["line"] as! [String: Any]
        let incoming = try Incoming.read(data(line)) { _ in anyAsk(s["for"] as! String) }
        guard case .answer(let id, let result) = incoming else {
            Issue.record("not an answer: \(line)")
            continue
        }
        #expect(id == (line["id"] as! NSNumber).uint64Value)
        switch result {
        case .success(let reply): #expect(same(replyJSON(reply), line["ok"]!), "\(line)")
        case .failure(let problem): #expect(same(json(problem), line["err"]!))
        }
    }
}

@Test func sampleEventsReadAndWriteBackTheSame() throws {
    var kinds = Set<String>()
    for s in part("events") {
        let line = s["line"] as! [String: Any]
        guard case .event(let e) = try Incoming.read(data(line), asked: { _ in nil }) else {
            Issue.record("not an event: \(line)")
            continue
        }
        if case .unknown = e { Issue.record("unknown: \(line)") }
        #expect(same(eventJSON(e), line), "\(line)")
        kinds.insert(line["event"] as! String)
    }
    #expect(
        kinds == [
            "text", "task", "model", "memory", "context", "error", "ask", "ended", "steer", "step", "tasks", "mission",
            "testing",
        ])
}

@Test func nullMeansNoneLikeAMissingField() throws {
    let withNulls = #"{"event":"task","chat":1,"message":2,"state":"done","why":null,"tokens":null}"#
    let without = #"{"event":"task","chat":1,"message":2,"state":"done"}"#
    let a = try Incoming.read(Data(withNulls.utf8)) { _ in nil }
    #expect(a == (try Incoming.read(Data(without.utf8)) { _ in nil }))
}

@Test func anEventFromALaterStageIsKeptByName() throws {
    let line = #"{"event":"files","chat":1,"changed":["a.rs"]}"#
    #expect(try Incoming.read(Data(line.utf8)) { _ in nil } == .event(.unknown("files")))
}

@Test func anAnswerToNoPendingAskIsRefused() {
    #expect(throws: DecodingError.self) { try Incoming.read(Data(#"{"id":9,"ok":{}}"#.utf8)) { _ in nil } }
}

@Test func asksOverOneMegabyteAreNotWritten() throws {
    let empty = #"{"ask":"chat.send","chat":1,"id":1,"text":""}"#.utf8.count
    let fits = Request(id: 1, ask: .chatSend(chat: 1, text: String(repeating: "a", count: Proto.maxLine - empty)))
    #expect(try fits.line()?.count == Proto.maxLine)
    let over = Request(id: 1, ask: .chatSend(chat: 1, text: String(repeating: "a", count: Proto.maxLine - empty + 1)))
    #expect(try over.line() == nil)
}

@Test func linesNeverHoldARawNewline() throws {
    let line = try #require(try Request(id: 1, ask: .chatSend(chat: 1, text: "a\nb\r\n\u{2028}c")).line())
    #expect(!line.contains(10))
}

// MARK: Lines and random input

/// A small seeded random source (xorshift64*), so failures can be repeated.
struct Rng {
    var state: UInt64
    mutating func next() -> UInt64 {
        state ^= state >> 12
        state ^= state << 25
        state ^= state >> 27
        return state &* 0x2545_F491_4F6C_DD1D
    }
    mutating func below(_ n: Int) -> Int { Int(next() % UInt64(max(n, 1))) }
}

private func expectedLines(_ data: Data) -> [LineReader.Line] {
    var parts = data.split(separator: 10, omittingEmptySubsequences: false)
    if parts.last?.isEmpty == true { parts.removeLast() }
    return parts.map { $0.count > Proto.maxLine ? .tooBig : .whole(Data($0)) }
}

private func readAll(_ data: Data, pieces: [Int]) -> [LineReader.Line] {
    var reader = LineReader()
    var lines: [LineReader.Line] = []
    var at = 0
    var i = 0
    while at < data.count {
        let n = min(max(pieces[i % pieces.count], 1), data.count - at)
        lines += reader.push(data.subdata(in: at..<at + n))
        at += n
        i += 1
    }
    return lines + reader.finish()
}

@Test func lineLimitIsExact() {
    var data = Data(repeating: 97, count: Proto.maxLine) + Data([10])
    data += Data(repeating: 98, count: Proto.maxLine + 1) + Data("\n{}\n".utf8)
    let lines = readAll(data, pieces: [4096])
    #expect(lines == [.whole(Data(repeating: 97, count: Proto.maxLine)), .tooBig, .whole(Data("{}".utf8))])
}

@Test func randomPiecesGiveTheSameLines() {
    var rng = Rng(state: 0x5EED_1E55)
    for _ in 0..<60 {
        var data = Data()
        for _ in 0..<rng.below(6) {
            let len =
                switch rng.below(4) {
                case 0: Proto.maxLine + rng.below(3) - 1
                case 1: rng.below(70_000)
                default: rng.below(40)
                }
            data += Data(repeating: UInt8(97 + rng.below(26)), count: len) + Data([10])
        }
        let pieces = (0..<5).map { _ in 1 + rng.below(100_000) }
        #expect(readAll(data, pieces: pieces) == expectedLines(data))
    }
}

@Test func randomAndChangedLinesNeverCrash() {
    var rng = Rng(state: 0x0BAD_CAFE)
    let lines = (part("answers") + part("events")).map { Array(data($0["line"]!)) }
    let alphabet = Array(#"{}[]":,0123456789-.eE truefalsnul\idokerrevent"#.utf8)
    var read = 0
    for round in 0..<20_000 {
        var l: [UInt8]
        if round % 4 == 0 {
            l = (0..<rng.below(64)).map { _ in UInt8(truncatingIfNeeded: rng.next()) }
        } else {
            l = lines[rng.below(lines.count)]
            for _ in 0...rng.below(4) {
                let at = rng.below(l.count + 1)
                let b = alphabet[rng.below(alphabet.count)]
                switch rng.below(3) {
                case 0 where at < l.count: l[at] = b
                case 1 where at < l.count: l.remove(at: at)
                default: l.insert(b, at: at)
                }
            }
        }
        if (try? Incoming.read(Data(l), asked: { _ in .chatList })) != nil { read += 1 }
    }
    #expect(read > 100)
}

import Foundation
import Testing

@testable import Localsmith

// The app's link to the real core (core/target/debug, built by `cargo test` first in `make test`),
// with a temporary data folder.

private let repo = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
private let coreBinary = repo.appendingPathComponent("core/target/debug/localsmith-core")

/// Collects what the link reports, safely across queues.
private final class Seen: @unchecked Sendable {
    private let lock = NSLock()
    private var all: [CoreLink.Status] = []
    func add(_ s: CoreLink.Status) { lock.withLock { all.append(s) } }
    var statuses: [CoreLink.Status] { lock.withLock { all } }
}

private func makeLink() -> (CoreLink, Seen, URL) {
    let home = FileManager.default.temporaryDirectory.appendingPathComponent("localsmith-link-\(UUID().uuidString)")
    let seen = Seen()
    let link = CoreLink(
        core: coreBinary, home: home, callbacks: DispatchQueue(label: "test"),
        onEvent: { _ in }, onStatus: { seen.add($0) })
    return (link, seen, home)
}

private func ask(_ link: CoreLink, _ a: Ask) async -> Result<Reply, Problem> {
    await withCheckedContinuation { c in link.ask(a) { c.resume(returning: $0) } }
}

private func until(_ seconds: Double = 5, _ check: () -> Bool) async -> Bool {
    let end = Date().addingTimeInterval(seconds)
    while !check() && Date() < end { try? await Task.sleep(for: .milliseconds(10)) }
    return check()
}

@Test func theCoreReportsItsVersion() {
    #expect(CoreLink.version(of: coreBinary) == "0.1.0")
    #expect(CoreLink.version(of: URL(fileURLWithPath: "/no/such/core")) == nil)
    #expect(AppInfo.mismatch(app: "0.1.0", core: "0.1.0") == nil)
    #expect(AppInfo.mismatch(app: "0.1.0", core: "0.2.0")?.hasPrefix("App and core don't match") == true)
    #expect(AppInfo.mismatch(app: "0.1.0", core: nil) != nil)
}

@Test func asksAreAnsweredAndStopIsQuick() async throws {
    let (link, seen, home) = makeLink()
    defer { try? FileManager.default.removeItem(at: home) }
    link.start()
    #expect(await ask(link, .chatCreate(text: "Hello")) == .success(.created(chat: 1, message: 1)))
    guard case .success(.chats(let chats, _)) = await ask(link, .chatList) else {
        Issue.record("no chat list")
        return
    }
    #expect(chats.map(\.title) == ["Hello"])
    let pid = try #require(link.pid)
    let t = Date()
    link.stop()
    #expect(Date().timeIntervalSince(t) < 1)
    #expect(kill(pid, 0) != 0, "the core is gone")
    #expect(await until { seen.statuses.last == .stopped })
}

@Test func aCrashedCoreIsRestartedOnceThenNot() async throws {
    let (link, seen, home) = makeLink()
    defer { try? FileManager.default.removeItem(at: home) }
    link.start()
    _ = await ask(link, .chatCreate(text: "Before the crash"))
    let first = try #require(link.pid)
    kill(first, SIGKILL)
    #expect(await until { link.pid != nil && link.pid != first })
    guard case .success(.chats(let chats, _)) = await ask(link, .chatList) else {
        Issue.record("no answer after the restart")
        return
    }
    // The worker may fail the task (no model here) before the kill; if not, the restart marks it.
    // Marking on restart itself is tested in the core (db.rs).
    #expect([.interrupted, .failed].contains(chats.first?.state), "the restarted core left nothing running")
    kill(try #require(link.pid), SIGKILL)
    #expect(await until { if case .failed = seen.statuses.last { true } else { false } })
    #expect(await ask(link, .chatList) == .failure(Problem(code: "core_stopped", text: "The core isn't running.")))
    #expect(seen.statuses.filter { $0 == .running }.count == 2)
}

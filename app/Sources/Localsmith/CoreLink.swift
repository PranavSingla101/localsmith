import Foundation

/// Starts the core and talks to it over a private pipe: asks out, answers and events in.
/// If the core stops by itself it's restarted once; a second stop is reported, not retried.
/// Everything runs on one private queue; callbacks arrive on the queue given at creation.
final class CoreLink: @unchecked Sendable {
    enum Status: Equatable, Sendable {
        case starting
        case running
        case stopped
        case failed(String)
    }

    typealias Done = @Sendable (Result<Reply, Problem>) -> Void

    private let core: URL
    private let home: URL?
    private let callbacks: DispatchQueue
    private let onEvent: @Sendable (Event) -> Void
    private let onStatus: @Sendable (Status) -> Void
    private let q = DispatchQueue(label: "localsmith.core")

    private var process: Process?
    private var input: FileHandle?
    private var reader = LineReader()
    private var nextId: UInt64 = 1
    private var pending: [UInt64: (Ask, Done)] = [:]
    private var restarts = 0
    private var stopping = false

    /// `home` moves the core's data folder; only tests set it.
    init(
        core: URL, home: URL? = nil, callbacks: DispatchQueue = .main,
        onEvent: @escaping @Sendable (Event) -> Void, onStatus: @escaping @Sendable (Status) -> Void
    ) {
        self.core = core
        self.home = home
        self.callbacks = callbacks
        self.onEvent = onEvent
        self.onStatus = onStatus
        signal(SIGPIPE, SIG_IGN)  // a write to a core that just died must fail, not end the app
    }

    /// The core's version, from `localsmith-core --version`, or nil if it can't be run.
    static func version(of core: URL) -> String? {
        let p = Process()
        let out = Pipe()
        p.executableURL = core
        p.arguments = ["--version"]
        p.standardOutput = out
        p.standardError = FileHandle.nullDevice
        guard (try? p.run()) != nil else { return nil }
        let data = out.fileHandleForReading.readDataToEndOfFile()
        p.waitUntilExit()
        let line = String(decoding: data, as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines)
        return line.hasPrefix(AppInfo.coreName + " ") ? String(line.dropFirst(AppInfo.coreName.count + 1)) : nil
    }

    var pid: Int32? { q.sync { process?.processIdentifier } }

    func start() {
        q.async { self.launch() }
    }

    func ask(_ ask: Ask, done: @escaping Done) {
        q.async {
            let id = self.nextId
            self.nextId += 1
            guard let input = self.input, let line = try? Request(id: id, ask: ask).line() else {
                self.deliver(done, .failure(Problem(code: "core_stopped", text: "The core isn't running.")))
                return
            }
            self.pending[id] = (ask, done)
            do {
                try input.write(contentsOf: line + Data([10]))
            } catch {
                self.pending[id] = nil
                self.deliver(done, .failure(Problem(code: "core_stopped", text: "The core isn't running.")))
            }
        }
    }

    /// Closes the pipe, which tells the core to finish; forced after `timeout`. Blocks until it's gone.
    func stop(timeout: TimeInterval = 5) {
        let p: Process? = q.sync {
            stopping = true
            try? input?.close()
            input = nil
            return process
        }
        guard let p else { return }
        let deadline = Date().addingTimeInterval(timeout)
        while p.isRunning && Date() < deadline { usleep(10_000) }
        if p.isRunning { p.terminate() }
        p.waitUntilExit()
        q.sync { self.process = nil }
        callbacks.async { self.onStatus(.stopped) }
    }

    // MARK: Inside the queue

    private func launch() {
        let p = Process()
        let toCore = Pipe()
        let fromCore = Pipe()
        p.executableURL = core
        p.standardInput = toCore
        p.standardOutput = fromCore
        p.standardError = FileHandle.nullDevice
        if let home {
            p.environment = ProcessInfo.processInfo.environment.merging(["LOCALSMITH_HOME": home.path]) { $1 }
        }
        p.terminationHandler = { [weak self] ended in
            guard let self else { return }
            self.q.async { self.ended(ended) }
        }
        fromCore.fileHandleForReading.readabilityHandler = { [weak self] h in
            let data = h.availableData
            if data.isEmpty { h.readabilityHandler = nil }
            guard let self else { return }
            self.q.async { self.received(data) }
        }
        reader = LineReader()
        status(.starting)
        do {
            try p.run()
        } catch {
            status(.failed("The core couldn't start: \(error.localizedDescription)"))
            return
        }
        process = p
        input = toCore.fileHandleForWriting
        status(.running)
    }

    private func received(_ data: Data) {
        let lines = data.isEmpty ? reader.finish() : reader.push(data)
        for case .whole(let line) in lines {
            guard let incoming = try? Incoming.read(line, asked: { self.pending[$0]?.0 }) else { continue }
            switch incoming {
            case .answer(let id, let result):
                if let (_, done) = pending.removeValue(forKey: id) { deliver(done, result) }
            case .event(let e):
                callbacks.async { self.onEvent(e) }
            }
        }
    }

    private func ended(_ p: Process) {
        guard p === process else { return }
        process = nil
        input = nil
        let lost = pending.values.map(\.1)
        pending = [:]
        for done in lost { deliver(done, .failure(Problem(code: "core_stopped", text: "The core stopped."))) }
        if stopping { return }
        if restarts == 0 {
            restarts += 1
            launch()
        } else {
            status(.failed("The core stopped twice, so it wasn't started again."))
        }
    }

    private func deliver(_ done: @escaping Done, _ result: Result<Reply, Problem>) {
        callbacks.async { done(result) }
    }

    private func status(_ s: Status) {
        callbacks.async { self.onStatus(s) }
    }
}

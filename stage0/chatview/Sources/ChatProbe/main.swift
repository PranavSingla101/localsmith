// Stage 0.6: does a 1,000-message AppKit chat stay smooth while streaming 30 tokens a second?
//   ChatProbe                 an open window to try by hand
//   ChatProbe measure OUT     runs the four parts below by itself, writes OUT (JSON) and quits
import AppKit
import QuartzCore

func footprintMB() -> Double {
    var info = task_vm_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
    let kr = withUnsafeMutablePointer(to: &info) { $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) } }
    return kr == KERN_SUCCESS ? Double(info.phys_footprint) / 1_048_576 : -1
}

/// The kernel's own split: memory charged to graphics (window and layer buffers on the GPU) is counted apart.
func graphicsMB() -> Double {
    var info = task_vm_info_data_t()
    var count = mach_msg_type_number_t(MemoryLayout<task_vm_info_data_t>.size / MemoryLayout<integer_t>.size)
    let kr = withUnsafeMutablePointer(to: &info) { $0.withMemoryRebound(to: integer_t.self, capacity: Int(count)) { task_info(mach_task_self_, task_flavor_t(TASK_VM_INFO), $0, &count) } }
    return kr == KERN_SUCCESS ? Double(info.ledger_tag_graphics_footprint + info.ledger_tag_graphics_footprint_compressed) / 1_048_576 : -1
}

func pct(_ xs: [Double], _ p: Double) -> Double {
    guard !xs.isEmpty else { return 0 }
    let s = xs.sorted(); return s[min(s.count - 1, Int(Double(s.count - 1) * p))]
}

final class Part {
    let name: String, seconds: Double
    var started = 0.0, frames: [Double] = [], tokens = 0, appendMs: [Double] = [], typedMs: [Double] = [], toFrameMs: [Double] = [], notes: [String: Any] = [:]
    init(_ name: String, _ seconds: Double) { self.name = name; self.seconds = seconds }
}

final class Probe: NSObject {
    let chat: Chat, box: Box, window: NSWindow, out: String?
    var stream = Stream(), timer: Timer?, link: CADisplayLink?
    var parts: [Part] = [], current = 0, last = 0.0, nominal = 1.0 / 60
    var memory: [Double] = [], own: [Double] = [], series: [[Double]] = [], trail: [Double] = [], startMB = 0.0, built = 0.0, firstFrame = 0.0, launched = CACurrentMediaTime()
    var scrollFrom = 0.0, scrollSpeed = 0.0, typedAt: Double? = nil, nextKey = 0.0, typed = 0, heldY = 0.0
    let phrase = Array("Please also add a test for the zero discount case, and keep the change small. ")

    init(chat: Chat, box: Box, window: NSWindow, out: String?) {
        self.chat = chat; self.box = box; self.window = window; self.out = out
        super.init()
        chat.onAppend = { [weak self] ms in guard let self, self.current < self.parts.count else { return }; self.parts[self.current].appendMs.append(ms) }
    }

    func start() {
        timer = Timer(timeInterval: 1.0 / 30, repeats: true) { [weak self] _ in self?.tick() }
        RunLoop.main.add(timer!, forMode: .common)                       // keeps streaming while you scroll
        guard out != nil else { return }
        parts = [Part("streaming at the bottom", 10), Part("scrolling the whole chat while streaming", 30),
                 Part("typing while streaming", 10), Part("scrolled up while streaming", 6)]
        link = chat.scroll.displayLink(target: self, selector: #selector(frame(_:)))
        link!.add(to: .main, forMode: .common)
        Timer.scheduledTimer(withTimeInterval: 0.25, repeats: true) { [weak self] _ in
            guard let self else { return }
            let m = footprintMB(), g = graphicsMB(); self.memory.append(m); self.own.append(m - g)
            if self.current < self.parts.count {
                let p = self.parts[self.current]
                p.notes["memory_peak_mb"] = max(m, p.notes["memory_peak_mb"] as? Double ?? 0)
                p.notes["own_peak_mb"] = max(m - g, p.notes["own_peak_mb"] as? Double ?? 0)
            }
            else if self.parts.isEmpty == false { self.trail.append(m) }
            self.series.append([Double(self.current), m, g])
        }
    }

    func tick() {
        let (tok, ends) = stream.token()
        if ends { chat.newMessage(Message(.agent, "")) } else { chat.append(tok) }
        if current < parts.count { parts[current].tokens += 1 }
    }

    @objc func frame(_ l: CADisplayLink) {
        let now = l.timestamp
        if firstFrame == 0 { firstFrame = CACurrentMediaTime() - launched }
        nominal = max(1.0 / 240, l.targetTimestamp - l.timestamp)
        guard current < parts.count else { return }
        let p = parts[current]
        if p.started == 0 { begin(p, now); last = now; return }
        p.frames.append((now - last) * 1000); last = now
        if let t = typedAt { p.toFrameMs.append((CACurrentMediaTime() - t) * 1000); typedAt = nil }
        drive(p, now)
        if now - p.started >= p.seconds || (p.name.hasPrefix("scrolling") && p.notes["reached_bottom"] != nil) { finish(p); current += 1; if current == parts.count { done() } }
    }

    func begin(_ p: Part, _ now: Double) {
        p.started = now
        switch current {
        case 0: chat.toBottom(); chat.follow = true
        case 1:
            let clip = chat.scroll.contentView
            clip.scroll(to: .zero); chat.scroll.reflectScrolledClipView(clip)
            scrollFrom = now; scrollSpeed = Double(chat.table.frame.height) / 25          // the whole chat in about 25 s
            p.notes["chat_height_pt"] = Double(chat.table.frame.height); p.notes["rows"] = chat.messages.count
        case 2: chat.toBottom(); chat.follow = true; window.makeFirstResponder(box.text); nextKey = now
        default:
            let clip = chat.scroll.contentView
            clip.scroll(to: NSPoint(x: 0, y: max(0, clip.bounds.origin.y - 2000))); chat.scroll.reflectScrolledClipView(clip)
            heldY = Double(clip.bounds.origin.y); p.notes["follow_after_scrolling_up"] = chat.follow
        }
    }

    func drive(_ p: Part, _ now: Double) {
        switch current {
        case 1:
            let clip = chat.scroll.contentView, bottom = Double(chat.table.frame.height - clip.bounds.height)
            let y = min(bottom, (now - scrollFrom) * scrollSpeed)
            clip.scroll(to: NSPoint(x: 0, y: y)); chat.scroll.reflectScrolledClipView(clip)
            if y >= bottom { p.notes["reached_bottom"] = now - p.started }
        case 2:
            if now >= nextKey {
                let ch = phrase[typed % phrase.count]; typed += 1; nextKey = now + 0.08            // 12.5 keys a second
                let t = CACurrentMediaTime()
                box.text.insertText(String(ch), replacementRange: box.text.selectedRange())
                box.view.superview?.layoutSubtreeIfNeeded()
                p.typedMs.append((CACurrentMediaTime() - t) * 1000); typedAt = t
            }
        default: break
        }
    }

    func finish(_ p: Part) {
        if current == 0 || current == 2 { p.notes["still_at_bottom"] = chat.atBottom }
        if current == 3 {
            p.notes["moved_pt"] = abs(Double(chat.scroll.contentView.bounds.origin.y) - heldY)
            p.notes["follow_at_end"] = chat.follow
        }
        if current == 2 { p.notes["box_height_pt"] = Double(box.height.constant); p.notes["typed"] = typed }
    }

    func summary(_ p: Part) -> [String: Any] {
        let late = p.frames.filter { $0 > nominal * 1000 * 1.5 }.count
        var d: [String: Any] = ["part": p.name, "frames": p.frames.count, "late_frames": late,
                                "late_pct": p.frames.isEmpty ? 0 : Double(late) / Double(p.frames.count) * 100,
                                "worst_frame_ms": p.frames.max() ?? 0, "p99_frame_ms": pct(p.frames, 0.99), "tokens": p.tokens,
                                "token_ms_p99": pct(p.appendMs, 0.99), "token_ms_max": p.appendMs.max() ?? 0]
        if !p.typedMs.isEmpty { d["key_ms_p95"] = pct(p.typedMs, 0.95); d["key_to_frame_ms_p95"] = pct(p.toFrameMs, 0.95); d["key_to_frame_ms_max"] = p.toFrameMs.max() ?? 0 }
        for (k, v) in p.notes { d[k] = v }
        return d
    }

    func done() {
        link?.invalidate(); timer?.invalidate()
        let ps = parts.map(summary)
        let frameMs = nominal * 1000
        var bad: [String] = []
        for d in ps {
            let name = d["part"] as! String
            if (d["late_pct"] as! Double) > 2 { bad.append("\(name): \(String(format: "%.1f", d["late_pct"] as! Double))% of frames late") }
            if (d["worst_frame_ms"] as! Double) > 100 { bad.append("\(name): a \(Int(d["worst_frame_ms"] as! Double)) ms stall") }
            if let k = d["key_to_frame_ms_p95"] as? Double, k > 50 { bad.append("typing: \(Int(k)) ms from key to screen (95th percentile)") }
            if d["still_at_bottom"] as? Bool == false { bad.append("\(name): didn't stay at the bottom") }
            if let m = d["moved_pt"] as? Double, m > 1 { bad.append("scrolled up: the chat moved \(Int(m)) pt by itself") }
        }
        if parts[1].notes["reached_bottom"] == nil { bad.append("scrolling never reached the bottom in time") }
        let peak = memory.max() ?? footprintMB(), ownPeak = own.max() ?? 0
        if ownPeak >= 90 { bad.append("the app's own memory peaked at \(Int(ownPeak)) MB") }
        let verdict = bad.isEmpty ? "PASSED" : "NOT PASSED: " + bad.joined(separator: "; ")
        let result: [String: Any] = ["parts": ps, "frame_ms": frameMs, "refresh_hz": 1000 / frameMs, "memory_mb": ["after_build": startMB, "peak": peak, "own_peak": ownPeak, "graphics_peak": series.map { $0[2] }.max() ?? 0, "end": footprintMB(), "graphics_end": graphicsMB()],
                                     "build_ms": built, "memory_series": series, "first_frame_s": firstFrame, "rows_at_end": chat.messages.count, "verdict": verdict]
        if let out, let data = try? JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys]) { try? data.write(to: URL(fileURLWithPath: out)) }
        print(String(format: "refresh %.0f Hz (%.1f ms a frame); built %d rows in %.0f ms; first frame after %.2f s", 1000 / frameMs, frameMs, chat.messages.count, built, firstFrame))
        for d in ps {
            var line = String(format: "%@: %d frames, %d late (%.2f%%), worst %.1f ms, p99 %.1f ms; %d tokens, each at most %.2f ms",
                              d["part"] as! String, d["frames"] as! Int, d["late_frames"] as! Int, d["late_pct"] as! Double, d["worst_frame_ms"] as! Double, d["p99_frame_ms"] as! Double, d["tokens"] as! Int, d["token_ms_max"] as! Double)
            if let k = d["key_to_frame_ms_p95"] as? Double { line += String(format: "; key handled in %.2f ms, on screen in %.1f ms (p95)", d["key_ms_p95"] as! Double, k) }
            print(line + String(format: "; memory up to %.1f MB (own %.1f MB)", d["memory_peak_mb"] as? Double ?? -1, d["own_peak_mb"] as? Double ?? -1))
        }
        print(String(format: "memory: %.1f MB after building; at most %.1f MB in all, of which the app's own at most %.1f MB and graphics at most %.1f MB; %.1f MB at the end (graphics %.1f MB)",
                     startMB, peak, ownPeak, series.map { $0[2] }.max() ?? 0, footprintMB(), graphicsMB()))
        print(verdict)
        NSApp.terminate(nil)
    }
}

let args = CommandLine.arguments
let out: String? = args.count >= 3 && args[1] == "measure" ? args[2] : nil
let app = NSApplication.shared
app.setActivationPolicy(.regular)
let t0 = CACurrentMediaTime()
let chat = Chat(makeChat(Int(ProcessInfo.processInfo.environment["PROBE_ROWS"] ?? "") ?? 1000)), box = Box()
let window = makeWindow(chat: chat, box: box)
chat.table.reloadData()
window.layoutIfNeeded()
chat.toBottom()
let probe = Probe(chat: chat, box: box, window: window, out: out)
probe.built = (CACurrentMediaTime() - t0) * 1000
probe.startMB = footprintMB()
chat.messages.append(Message(.agent, "")); chat.table.insertRows(at: IndexSet(integer: chat.messages.count - 1)); chat.toBottom()
window.makeKeyAndOrderFront(nil)
app.activate(ignoringOtherApps: true)
probe.start()
app.run()

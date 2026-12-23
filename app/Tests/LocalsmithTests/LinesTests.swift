import AppKit
import SwiftUI
import Testing

@testable import Localsmith

/// The view drawn dark at one pixel a point, and whether a pixel has the line colour.
@MainActor private func drawn(_ view: some View, _ size: NSSize) throws -> (Int, Int) -> Bool {
    let host = NSHostingView(rootView: view.frame(width: size.width, height: size.height))
    let window = NSWindow(
        contentRect: NSRect(origin: .zero, size: size), styleMask: .borderless, backing: .buffered, defer: false)
    window.appearance = NSAppearance(named: .darkAqua)
    window.contentView = host
    host.layoutSubtreeIfNeeded()
    let map = try #require(
        NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height), bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
            bitsPerPixel: 0))
    host.cacheDisplay(in: host.bounds, to: map)
    return { x, y in
        guard let c = map.colorAt(x: x, y: y)?.usingColorSpace(.deviceRGB) else { return false }
        return abs(c.redComponent - 0.21) < 0.03 && abs(c.blueComponent - 0.21) < 0.03
    }
}

/// 23 Dec: messages were cut off under the title bar with no line, and the panel's edge hung below it.
@MainActor @Test func aLineRunsUnderTheTitleBarAndThePanelsEdgeMeetsIt() throws {
    let model = AppModel(link: nil)
    model.screen = .chat(1)
    model.tasksOpen = [1]
    let line = try drawn(MainView(model: model), NSSize(width: 1100, height: 700))
    let y = try #require((0..<120).first { y in (500..<1090).allSatisfy { line($0, y) } }, "a line right across")
    let edge = (500..<1090).first { x in (y..<690).allSatisfy { line(x, $0) } }
    #expect(edge != nil, "the panel's edge runs from that line to the bottom")
}

@MainActor @Test func theFilesPanelsLinesMeet() throws {
    let model = AppModel(link: nil)
    let project = ProjectInfo(project: 1, name: "a", path: "/tmp/a", missing: false, env: false, notes: .absent)
    let line = try drawn(FilesPanel(model: model, chat: 1, project: project), NSSize(width: 501, height: 400))
    #expect((10..<390).allSatisfy { line(0, $0) }, "its edge")
    #expect((20..<80).contains { y in (0..<490).allSatisfy { line($0, y) } }, "the header's line starts at it")
}

/// 23 Dec: opening a panel cut the last line off replies: rows were measured wider than drawn, and
/// kept an old height.
@MainActor @Test func rowsFitTheirTextAsAPanelOpensAndCloses() async throws {
    let text = "I will write the additions with the file tools instead, and more words so it wraps when narrow."
    let run = "Run cd spendwise && python3 spendwise.py sample_expenses.csv report.html && python3 spendwise.py x"
    let rows: [ChatRow] = (1...12).flatMap { (i: UInt64) -> [ChatRow] in
        [.agent(id: i, text: text), .step(id: i, text: run, problem: false, tool: "run_command")]
    }
    func beside(_ panel: CGFloat) -> some View {
        HStack(spacing: 0) {
            ChatList(chat: 1, rows: rows)
            Color.gray.frame(width: panel)
        }
    }
    let host = NSHostingView(rootView: beside(0))
    let window = NSWindow(
        contentRect: NSRect(x: 0, y: 0, width: 1272, height: 800), styleMask: .titled, backing: .buffered,
        defer: false)
    window.isReleasedWhenClosed = false
    window.contentView = host
    window.alphaValue = 0
    window.orderBack(nil)
    defer { window.close() }
    func find(_ v: NSView) -> ListTable? { v as? ListTable ?? v.subviews.lazy.compactMap(find).first }
    for panel in [0, 301, 501, 301, 0, 501, 0] as [CGFloat] {
        host.rootView = beside(panel)
        try await Task.sleep(for: .milliseconds(150))
        let table = try #require(find(host))
        let l = try #require(table.dataSource as? Lister)
        for row in 0..<rows.count {
            guard let view = table.view(atColumn: 0, row: row, makeIfNecessary: false) else { continue }
            #expect(view.frame.width == table.bounds.width, "drawn as wide as measured")
            let needs = l.height(of: row, width: view.frame.width)
            #expect(view.frame.height == needs && table.rect(ofRow: row).height == needs, "row \(row), panel \(panel)")
        }
    }
}

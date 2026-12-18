import Foundation
import SwiftUI
import Testing

@testable import Localsmith

@Test func zoomStepsUpAndDownAndStopsAtTheEnds() {
    #expect(Zoom.step(1, by: 1) == 1.1)
    #expect(Zoom.step(1, by: -1) == 0.9)
    #expect(Zoom.step(2, by: 1) == 2, "no bigger than 200%")
    #expect(Zoom.step(0.8, by: -1) == 0.8, "no smaller than 80%")
    #expect(Zoom.step(1.2, by: 1) == 1.5, "between steps: the next one up")
}

@MainActor @Test func zoomIsKeptAndActualSizeGoesBackToOne() throws {
    let d = try #require(UserDefaults(suiteName: "zoom-test-\(UUID())"))
    #expect(Zoom.saved(d) == 1, "none saved: actual size")
    let m = AppModel(link: nil)
    m.zoom = 1
    m.zoom(by: 1, defaults: d)
    m.zoom(by: 1, defaults: d)
    #expect(m.zoom == 1.25 && Zoom.saved(d) == 1.25, "kept for the next launch")
    m.zoom(by: 0, defaults: d)
    #expect(m.zoom == 1 && Zoom.saved(d) == 1)
    d.set(7.0, forKey: Zoom.key)
    #expect(Zoom.saved(d) == 1, "a saved zoom that isn't a step is ignored")
}

@Test func textStylesHaveMacOSSizes() {
    #expect(Font.TextStyle.body.points == 13)
    #expect(Font.TextStyle.callout.points == 12)
    #expect(Font.TextStyle.caption.points == 10)
    #expect(Font.TextStyle.title2.points == 17)
}

/// Zoom scales text only through `zfont`, so a plain `.font(` would stay small when zoomed.
@Test func everyFontInTheAppIsZoomed() throws {
    let sources = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appendingPathComponent("../../Sources/Localsmith").standardized
    var plain: [String] = []
    for name in try FileManager.default.contentsOfDirectory(atPath: sources.path) where name.hasSuffix(".swift") {
        let text = try String(contentsOf: sources.appendingPathComponent(name), encoding: .utf8)
        if name != "Zoom.swift", text.contains(".font(") { plain.append(name) }
    }
    #expect(plain.isEmpty, "use .zfont: \(plain)")
}

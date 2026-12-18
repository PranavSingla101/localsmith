import SwiftUI

/// Zoom (View menu): ⌘+ bigger, ⌘− smaller, ⌘0 actual size, kept between launches. It scales
/// every text size, as Mail and Messages do. Scaling the whole window (SwiftUI's scaleEffect, or
/// the window's coordinates) drew it bigger but left clicks at the unzoomed places (18 Dec).
enum Zoom {
    static let steps: [Double] = [0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0]
    static let key = "zoom"

    /// The next step up or down from `now`, staying within the steps.
    static func step(_ now: Double, by: Int) -> Double {
        let at = steps.firstIndex { $0 >= now - 0.001 } ?? steps.count - 1
        return steps[min(max(at + by, 0), steps.count - 1)]
    }

    /// The saved zoom, or 1 if none or one that isn't a step.
    static func saved(_ d: UserDefaults = .standard) -> Double {
        let z = d.double(forKey: key)
        return steps.contains(z) ? z : 1
    }
}

extension AppModel {
    func zoom(by: Int, defaults: UserDefaults = .standard) {
        zoom = by == 0 ? 1 : Zoom.step(zoom, by: by)
        defaults.set(zoom, forKey: Zoom.key)
    }
}

extension EnvironmentValues {
    /// The window's zoom, set at the top of the main window.
    @Entry var zoom: Double = 1
}

extension Font.TextStyle {
    /// macOS's size for the style, in points, before zoom.
    var points: CGFloat {
        switch self {
        case .largeTitle: 26
        case .title: 22
        case .title2: 17
        case .title3: 15
        case .callout: 12
        case .subheadline: 11
        case .footnote, .caption, .caption2: 10
        default: 13  // body, headline
        }
    }
}

/// A font at its size times the zoom.
private struct Zoomed: ViewModifier {
    @Environment(\.zoom) private var zoom
    let size: CGFloat
    let weight: Font.Weight
    let design: Font.Design

    func body(content: Content) -> some View {
        content.font(.system(size: size * zoom, weight: weight, design: design))
    }
}

extension View {
    /// A text style's font, zoomed. Use instead of `.font(.callout)` and the like.
    func zfont(_ style: Font.TextStyle, weight: Font.Weight? = nil, design: Font.Design = .default) -> some View {
        modifier(Zoomed(size: style.points, weight: weight ?? (style == .headline ? .bold : .regular), design: design))
    }

    /// A text style's font at a zoom given here, for views the zoom value doesn't reach
    /// (the sidebar's rows).
    func zfont(_ style: Font.TextStyle, zoom: Double, weight: Font.Weight = .regular) -> some View {
        font(.system(size: style.points * zoom, weight: weight))
    }

    /// A font of this size, zoomed. Use instead of `.font(.system(size:))`.
    func zfont(size: CGFloat, weight: Font.Weight = .regular, design: Font.Design = .default) -> some View {
        modifier(Zoomed(size: size, weight: weight, design: design))
    }
}

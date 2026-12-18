import SwiftUI

/// Zoom (View menu): ⌘+ bigger, ⌘− smaller, ⌘0 actual size, as in Claude. The whole window is
/// scaled, kept between launches.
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

/// Lays the content out at its size divided by the zoom, then scales it up to fill the window.
struct Zoomed: ViewModifier {
    let scale: Double

    func body(content: Content) -> some View {
        if scale == 1 {
            content
        } else {
            GeometryReader { g in
                content
                    .frame(width: g.size.width / scale, height: g.size.height / scale)
                    .scaleEffect(scale, anchor: .topLeading)
            }
        }
    }
}

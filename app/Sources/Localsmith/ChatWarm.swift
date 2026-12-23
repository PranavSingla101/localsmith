import AppKit

/// Measures a chat's rows ahead for the widths it has with a panel open or closed, a little at a
/// time while nothing else happens. Measured at the click, a long chat held the panel up (23 Dec).
extension Lister {
    /// The Tasks and Files panels as they open, with their edge.
    static let panels: [CGFloat] = [0, TasksPanel.usual + 1, FilesPanel.usual + 1]

    /// Starts once the rows have been still for a moment, so a streaming reply isn't held up.
    func warm(besides panel: CGFloat, after wait: Duration = .milliseconds(300)) {
        warming?.cancel()
        guard rows.count <= 1000 else { return }  // the kept heights have a limit
        warming = Task { [weak self] in
            try? await Task.sleep(for: wait)
            guard let full = self?.table.map({ $0.bounds.width + panel }), full > 600 else { return }
            for width in Self.panels.map({ full - $0 }) {
                var row = 0
                while let self, !Task.isCancelled, row < self.rows.count {
                    let start = ContinuousClock.now
                    while row < self.rows.count, ContinuousClock.now - start < .milliseconds(4) {
                        _ = self.height(of: row, width: width)
                        row += 1
                    }
                    try? await Task.sleep(for: .milliseconds(8))
                }
            }
        }
    }
}

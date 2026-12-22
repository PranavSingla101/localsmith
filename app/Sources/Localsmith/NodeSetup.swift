import SwiftUI

/// Finds a Node that commands can't reach yet, so it can be added as a tool folder in one click
/// (GUARDRAILS section 10). It only looks and offers: adding is your click, and the core checks
/// the folder as it does any other.
struct NodeSetup {
    var home = NSHomeDirectory()
    /// Where commands find programs without a tool folder.
    var builtIn = ["/opt/homebrew/bin", "/usr/bin", "/bin"]

    struct Found: Equatable {
        let version, path: String
    }

    /// The Node to offer, or nil if commands have one already or none is found.
    func toAdd(_ folders: [String]) -> Found? {
        let reached = builtIn + folders.flatMap { [$0 + "/bin", $0] }
        if reached.contains(where: { runs($0 + "/node") }) { return nil }
        let nvm = home + "/.nvm"
        let wanted = (try? String(contentsOfFile: nvm + "/alias/default", encoding: .utf8)) ?? ""
        return newest(nvm + "/versions/node", wanted: wanted)
            ?? newest(home + "/.local/share/fnm/node-versions", inside: "/installation")
            ?? newest(home + "/.local/share/mise/installs/node")
            ?? newest(home + "/.asdf/installs/nodejs")
    }

    private func runs(_ path: String) -> Bool { FileManager.default.isExecutableFile(atPath: path) }

    /// The newest version in a version manager's folder, or the newest of the one it's set to.
    private func newest(_ folder: String, inside: String = "", wanted: String = "") -> Found? {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder)) ?? []
        let all = names.filter { runs("\(folder)/\($0)\(inside)/bin/node") }
            .compactMap { name in Self.numbers(name).map { (name: name, numbers: $0) } }
            .sorted { $0.numbers.lexicographicallyPrecedes($1.numbers) }
        let set = Self.numbers(wanted.trimmingCharacters(in: .whitespacesAndNewlines))
        guard let best = all.last(where: { v in set.map { v.numbers.starts(with: $0) } ?? false }) ?? all.last
        else { return nil }
        return Found(
            version: best.name.hasPrefix("v") ? best.name : "v" + best.name, path: "\(folder)/\(best.name)\(inside)")
    }

    /// "v24.18.0" as [24, 18, 0]; nil if it isn't a version.
    private static func numbers(_ version: String) -> [Int]? {
        let parts = (version.hasPrefix("v") ? version.dropFirst() : version[...]).split(separator: ".").map { Int($0) }
        return parts.isEmpty || parts.contains(nil) ? nil : parts.compactMap { $0 }
    }
}

extension AppModel {
    /// The Node to offer in a chat: its project has a package.json, and commands can't run Node.
    func nodeOffer(in chat: UInt64, setup: NodeSetup = NodeSetup()) -> NodeSetup.Found? {
        guard !nodeDeclined, settings["tool_folders"] != nil,
            let id = chats.first(where: { $0.chat == chat })?.project,
            let project = projects.first(where: { $0.project == id }), !project.missing,
            FileManager.default.fileExists(atPath: project.path + "/package.json")
        else { return nil }
        return setup.toAdd(toolFolders)
    }
}

/// The offer above the message box.
struct NodeOffer: View {
    let model: AppModel
    let found: NodeSetup.Found

    var body: some View {
        HStack {
            Image(systemName: "shippingbox").foregroundStyle(Color(Look.quiet)).accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text("Commands can't use Node yet, so tests and scripts here won't run.")
                Text(model.toolsProblem ?? "They'd be able to read and run \(found.path)")
                    .zfont(.callout).foregroundStyle(Color(model.toolsProblem == nil ? Look.quiet : Look.red))
                    .textSelection(.enabled)
            }
            Spacer()
            Button("Add Node \(found.version)") { model.addToolFolder(found.path) }
                .accessibilityHint("Adds it to the tool folders in Settings")
            Button("Not now") { model.nodeDeclined = true }.buttonStyle(.plain).foregroundStyle(Color(Look.quiet))
        }
        .padding(10).background(Color(Look.card)).clipShape(RoundedRectangle(cornerRadius: 8))
    }
}

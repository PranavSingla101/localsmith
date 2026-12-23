import Foundation
import Testing

@testable import Localsmith

/// A home folder with the programs given, each a file that can run.
private func home(_ programs: [String], nvm: String? = nil) throws -> NodeSetup {
    let root = FileManager.default.temporaryDirectory.appendingPathComponent("node-\(UUID().uuidString)").path
    for p in programs {
        let at = root + "/" + p
        try FileManager.default.createDirectory(
            atPath: (at as NSString).deletingLastPathComponent, withIntermediateDirectories: true)
        FileManager.default.createFile(atPath: at, contents: Data(), attributes: [.posixPermissions: 0o755])
    }
    if let nvm {
        try FileManager.default.createDirectory(atPath: root + "/.nvm/alias", withIntermediateDirectories: true)
        try nvm.write(toFile: root + "/.nvm/alias/default", atomically: true, encoding: .utf8)
    }
    return NodeSetup(home: root, builtIn: [root + "/brew"])
}

private let nvm = [9, 22, 24].map { ".nvm/versions/node/v\($0).1.0/bin/node" }

@Test func theNewestNodeOrTheOneNvmIsSetToIsFound() throws {
    #expect(try home(nvm).toAdd([])?.version == "v24.1.0", "by number: 24 is above 9")
    let set = try home(nvm, nvm: "22\n")
    #expect(set.toAdd([])?.path == set.home + "/.nvm/versions/node/v22.1.0")
    #expect(try home(nvm, nvm: "lts/*").toAdd([])?.version == "v24.1.0", "a name it can't follow: the newest")
    let mise = try home([".local/share/mise/installs/node/23.0.1/bin/node"])
    #expect(mise.toAdd([])?.version == "v23.0.1")
    let fnm = try home([".local/share/fnm/node-versions/v20.0.0/installation/bin/node"])
    #expect(fnm.toAdd([])?.path.hasSuffix("/v20.0.0/installation") == true)
}

@Test func nothingIsOfferedWhenCommandsHaveNodeOrThereIsNone() throws {
    #expect(try home([]).toAdd([]) == nil)
    #expect(try home(nvm + ["brew/node"]).toAdd([]) == nil, "Homebrew's is on the path")
    let s = try home(nvm)
    #expect(s.toAdd([s.home + "/.nvm/versions/node/v9.1.0"]) == nil, "one is added already")
    #expect(s.toAdd([s.home + "/.bun"]) != nil, "another tool isn't Node")
}

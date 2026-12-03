// swift-tools-version:6.0
import PackageDescription

let package = Package(
    name: "ChatProbe",
    platforms: [.macOS(.v14)],
    targets: [.executableTarget(name: "ChatProbe", path: "Sources/ChatProbe", swiftSettings: [.swiftLanguageMode(.v5)])]
)

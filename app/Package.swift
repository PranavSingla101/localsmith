// swift-tools-version:6.2
// The Localsmith app. macOS 26 or later (REQUIREMENTS D28). No Swift libraries (docs/backend/0-MAP.md section 5).
import PackageDescription

let package = Package(
    name: "Localsmith",
    platforms: [.macOS(.v26)],
    targets: [
        .executableTarget(name: "Localsmith", path: "Sources/Localsmith"),
        .testTarget(name: "LocalsmithTests", dependencies: ["Localsmith"], path: "Tests/LocalsmithTests"),
    ]
)

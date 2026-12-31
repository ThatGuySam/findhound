// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "Findhound",
    platforms: [.macOS(.v15)],
    targets: [
        .executableTarget(name: "Findhound", swiftSettings: [.swiftLanguageMode(.v5)]),
        .testTarget(
            name: "FindhoundTests", dependencies: ["Findhound"],
            swiftSettings: [.swiftLanguageMode(.v5)]),
    ]
)

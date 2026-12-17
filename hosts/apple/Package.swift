// swift-tools-version: 6.1
// Pins the Swift renderer used by the Apple host intake tests. This is not an
// app project; the generators copy Sources/ into each generated Apple app.
import PackageDescription

let package = Package(
    name: "TertiumHost",
    platforms: [.macOS(.v14)],
    dependencies: [
        .package(url: "https://github.com/a2ui-project/a2ui.git", revision: "f30d0c1bf36cdb69e6ed3ed412c17737b7b8575f")
    ],
    targets: [
        .testTarget(
            name: "RendererIntakeTests",
            dependencies: [
                .product(name: "A2UISwiftCore", package: "a2ui"),
                .product(name: "BasicCatalog", package: "a2ui")
            ],
            path: ".",
            exclude: ["bridge", "README.md", "Sources/ControlRegistry.swift", "Sources/GeneratedApp.swift",
                      "Sources/HostRequests.swift", "Sources/NativeSession.swift", "Sources/NativeTheme.swift"],
            sources: ["Sources/SessionEvents.swift", "Tests/RendererIntakeTests"]
        )
    ]
)

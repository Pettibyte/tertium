// swift-tools-version: 6.1
// macOS renderer probe. Mounts the pinned A2UI SwiftUI renderer against the
// shared wire fixtures. This is not a generated app and does not link Rust.
import PackageDescription

let package = Package(
    name: "TertiumMacOSProbe",
    platforms: [.macOS(.v14)],
    dependencies: [
        .package(url: "https://github.com/a2ui-project/a2ui.git", revision: "f30d0c1bf36cdb69e6ed3ed412c17737b7b8575f"),
        // OrderedJSON is a product of swift-json-schema, a transitive a2ui
        // dependency. SwiftPM only imports declared products, so declare it
        // with the same constraint a2ui uses.
        .package(url: "https://github.com/ajevans99/swift-json-schema.git", .upToNextMinor(from: "0.13.1"))
    ],
    targets: [
        .executableTarget(
            name: "MacOSProbe",
            dependencies: [
                // A2UISwiftCore bundles the A2UICore and A2UIJSON modules.
                .product(name: "A2UISwiftCore", package: "a2ui"),
                .product(name: "A2UISwiftUI", package: "a2ui"),
                .product(name: "BasicCatalogSwiftUI", package: "a2ui"),
                .product(name: "OrderedJSON", package: "swift-json-schema")
            ],
            path: "Sources/MacOSProbe"
        )
    ]
)
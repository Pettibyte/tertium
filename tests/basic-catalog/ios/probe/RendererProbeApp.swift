// Disposable catalog probe: renders only the catalog_check surface fixture.
// Copy of samples/ios-probe with the validation-form wiring removed so one
// fixture exercises all 18 basic-catalog controls at once.
import A2UICore
import A2UISwiftUI
import BasicCatalogSwiftUI
import OrderedJSON
import SwiftUI

@main
struct RendererProbeApp: App {
    @StateObject private var probe = RendererProbe()

    var body: some Scene {
        // Keep one renderer and one surface for the lifetime of the window.
        WindowGroup {
            VStack {
                if let surface = probe.surface {
                    A2UISwiftUI.Surface(viewModel: surface, catalogs: probe.catalogs)
                        .padding()
                }
                if let error = probe.error {
                    Text(error).accessibilityIdentifier("probe-error")
                }
            }
        }
    }
}

@MainActor
private final class RendererProbe: ObservableObject {
    let catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)]
    @Published private(set) var surface: SurfaceViewModel?
    @Published private(set) var error: String?
    private let processor: MessageProcessor

    init() {
        // Strict mode so an invalid catalog message fails loudly instead of vanishing.
        processor = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
        do {
            // Apply the single catalog fixture and keep the rendered surface alive.
            try apply(read("surface"))
            guard let started = processor.surfaceGroupModel["catalog_check"] else {
                throw ProbeError.missingSurface
            }
            surface = started
        } catch {
            self.error = String(describing: error)
        }
    }

    private func apply(_ bytes: Data) throws {
        // The renderer processes the same message shape as the fixture, without a translation layer.
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: bytes))
    }

    private func read(_ name: String) throws -> Data {
        // Xcode copies the files from the fixtures directory into the app bundle.
        guard let url = Bundle.main.url(forResource: name, withExtension: "json") else {
            throw ProbeError.missingFixture(name)
        }
        return try Data(contentsOf: url)
    }

    private enum ProbeError: Error {
        case missingFixture(String)
        case missingSurface
    }
}
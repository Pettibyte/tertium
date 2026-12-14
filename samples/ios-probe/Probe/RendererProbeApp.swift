// Renders exact upstream fixtures independently of the generated application.
// The host does not implement the form rules.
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
        // Use strict mode so invalid messages fail the probe instead of disappearing.
        processor = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
        do {
            let fixture = try read("action")
            let expected = try JSONDecoder().decode(RendererToAgentMessage.self, from: fixture)
            let patch = try read("validation-update")
            processor.outboundListener = { [weak self] message in
                // Do not apply an update within the renderer's action callback.
                Task { @MainActor [weak self] in self?.receive(message, expected: expected, patch: patch) }
            }
            try apply(read("surface"))
            guard case .action(let action) = expected,
                  let started = processor.surfaceGroupModel[action.surfaceID] else {
                throw ProbeError.missingSurface
            }
            surface = started
        } catch {
            self.error = String(describing: error)
        }
    }

    private func receive(_ message: RendererToAgentMessage, expected: RendererToAgentMessage, patch: Data) {
        // Test the renderer's output except the timestamp, which changes on each action.
        guard case .action(let action) = message, case .action(let fixture) = expected,
              action.version == fixture.version, action.surfaceID == fixture.surfaceID,
              action.sourceComponentID == fixture.sourceComponentID, action.name == fixture.name,
              action.context == fixture.context else {
            error = "Unexpected renderer message: \(message)"
            return
        }
        do { try apply(patch) } catch { self.error = String(describing: error) }
    }

    private func apply(_ bytes: Data) throws {
        // The renderer processes the same message shape as the fixture, without a translation layer.
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: bytes))
    }

    private func read(_ name: String) throws -> Data {
        // Xcode copies the files directly from samples/validation-form.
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

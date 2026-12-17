// Renders exact upstream fixtures independently of the generated application.
// The host does not implement the form rules. This mirrors the iOS probe in
// samples/ios-probe, but loads fixtures from the checkout instead of an app
// bundle so the probe stays a plain SwiftPM executable.
//
// Two modes share the same fixture pipeline:
//   MacOSProbe        opens a window and waits for interaction, like the iOS probe.
//   MacOSProbe --check
//                    runs the fixture pipeline headlessly and prints PASS/FAIL,
//                    for verification where no window server session exists.
import A2UICore
import A2UISwiftUI
import BasicCatalogSwiftUI
import Foundation
import OrderedJSON
import SwiftUI

// The default mode is the GUI probe. --check avoids starting a window.
// --snapshot <path> renders the surface to a PNG without a window.
@main
enum ProbeMain {
    static func main() {
        if CommandLine.arguments.contains("--check") {
            let ok = MainActor.assumeIsolated { runCheck() }
            fflush(stdout)
            exit(ok ? 0 : 1)
        }
        if let index = CommandLine.arguments.firstIndex(of: "--snapshot"),
           CommandLine.arguments.indices.contains(index + 1) {
            let ok = MainActor.assumeIsolated { runSnapshot(to: CommandLine.arguments[index + 1]) }
            fflush(stdout)
            exit(ok ? 0 : 1)
        }
        MacOSProbeApp.main()
    }
}

// Shared fixtures live in tests/session/fixtures relative to the checkout.
// This file is at <root>/samples/macos-probe/Sources/MacOSProbe/ProbeApp.swift.
private func fixtureData(_ name: String) throws -> Data {
    let fixtures = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent() // MacOSProbe
        .deletingLastPathComponent() // Sources
        .deletingLastPathComponent() // macos-probe
        .deletingLastPathComponent() // samples
        .deletingLastPathComponent() // repository root
        .appendingPathComponent("tests/session/fixtures")
    let url = fixtures.appendingPathComponent("\(name).json")
    guard FileManager.default.fileExists(atPath: url.path) else {
        throw ProbeError.missingFixture(name)
    }
    return try Data(contentsOf: url)
}

/// Thread-safe holder for the one action the renderer emits during the check.
/// The listener is @Sendable and may run off the main thread.
private final class ActionCapture: @unchecked Sendable {
    private let lock = NSLock()
    private var stored: RendererToAgentMessage?
    func store(_ message: RendererToAgentMessage) {
        lock.lock()
        stored = message
        lock.unlock()
    }
    func take() -> RendererToAgentMessage? {
        lock.lock()
        defer { lock.unlock() }
        return stored
    }
}

/// Headless check of the same pipeline the GUI drives: create the surface from
/// the fixture, confirm the bound data model resolves, trigger the submit
/// action the same way the button does, compare the emitted action with the
/// fixture, then apply the validation-update patch. Returns true only when
/// every step passes. The renderer types are MainActor-isolated, so the check
/// runs linearly on the main actor; a helper closure would not inherit that
/// isolation.
@MainActor
private func runCheck() -> Bool {
    var allOK = true
    func record(_ ok: Bool, _ name: String) {
        print(ok ? "PASS: \(name)" : "FAIL: \(name)")
        allOK = ok && allOK
    }
    let capture = ActionCapture()
    let catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)]
    // Use strict mode so invalid messages fail the check instead of disappearing.
    let processor = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
    processor.outboundListener = { capture.store($0) }
    do {
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: fixtureData("surface")))
        record(processor.surfaceGroupModel["shared_form"] != nil, "surface fixture applies")
    } catch {
        record(false, "surface fixture applies: \(error)")
    }
    do {
        let model = processor.getRendererDataModel(surfaceID: "shared_form")
        record(model?.objectValue?["reference"] != nil, "initial data model exposes /reference")
    } catch {
        record(false, "initial data model exposes /reference: \(error)")
    }
    do {
        // Resolve the submit node the same way A2UIButton does, then trigger it.
        guard let surface = processor.surfaceGroupModel["shared_form"],
              let submit = surface.rootNode?.allChildNodes.first(where: { $0.id == "submit" }),
              let action = submit.action(for: "action", userActivation: true) else {
            record(false, "submit action resolves")
            return false
        }
        record(true, "submit action resolves")
        // The fixture expects the bound reference to read "AB" at trigger time.
        surface.dataModel.set("/reference", value: .string("AB"))
        action()
        // The listener may deliver through a background task; pump the main runloop briefly.
        let deadline = Date().addingTimeInterval(2)
        while capture.take() == nil, Date() < deadline {
            RunLoop.main.run(until: Date().addingTimeInterval(0.02))
        }
        let expected = try JSONDecoder().decode(RendererToAgentMessage.self, from: fixtureData("action"))
        guard case .some(.action(let emitted)) = capture.take(), case .action(let want) = expected,
              emitted.version == want.version, emitted.surfaceID == want.surfaceID,
              emitted.sourceComponentID == want.sourceComponentID, emitted.name == want.name,
              emitted.context == want.context else {
            record(false, "action emission matches fixture")
            return allOK
        }
        record(true, "action emission matches fixture")
    } catch {
        record(false, "action step: \(error)")
    }
    do {
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: fixtureData("validation-update")))
        let status = processor.getRendererDataModel(surfaceID: "shared_form")?.objectValue?["status"]?.stringValue
        record(status == "Enter at least three characters.", "validation-update sets /status")
    } catch {
        record(false, "validation-update applies: \(error)")
    }
    return allOK
}

/// Headless rendering evidence: mount the fixture surface and write a PNG via
/// ImageRenderer, which draws into a bitmap without a window server session.
/// Returns true only when the snapshot file is written.
@MainActor
private func runSnapshot(to path: String) -> Bool {
    do {
        let catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)]
        let processor = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: fixtureData("surface")))
        guard let surface = processor.surfaceGroupModel["shared_form"] else {
            print("FAIL: snapshot: surface shared_form not created")
            return false
        }
        let renderer = ImageRenderer(content: A2UISwiftUI.Surface(viewModel: surface, catalogs: catalogs).frame(width: 480, height: 320))
        renderer.scale = 2
        guard let image = renderer.nsImage,
              let tiff = image.tiffRepresentation,
              let bitmap = NSBitmapImageRep(data: tiff),
              let png = bitmap.representation(using: .png, properties: [:]),
              (try? png.write(to: URL(fileURLWithPath: path))) != nil else {
            print("FAIL: snapshot: could not write \(path)")
            return false
        }
        print("PASS: snapshot: wrote \(path)")
        return true
    } catch {
        print("FAIL: snapshot: \(error)")
        return false
    }
}

private enum ProbeError: Error {
    case missingFixture(String)
    case missingSurface
}

struct MacOSProbeApp: App {
    @StateObject private var probe = MacOSProbe()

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
private final class MacOSProbe: ObservableObject {
    let catalogs = [BasicCatalogImplementation.makeCatalog(version: .v10)]
    @Published private(set) var surface: SurfaceViewModel?
    @Published private(set) var error: String?
    private let processor: MessageProcessor

    init() {
        // Use strict mode so invalid messages fail the probe instead of disappearing.
        processor = MessageProcessor(catalogs: catalogs, validationConfig: .strict)
        do {
            let fixture = try fixtureData("action")
            let expected = try JSONDecoder().decode(RendererToAgentMessage.self, from: fixture)
            let patch = try fixtureData("validation-update")
            processor.outboundListener = { [weak self] message in
                // Do not apply an update within the renderer's action callback.
                Task { @MainActor [weak self] in self?.receive(message, expected: expected, patch: patch) }
            }
            try apply(fixtureData("surface"))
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
}
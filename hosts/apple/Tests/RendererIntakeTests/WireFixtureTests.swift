// Checks the pinned Swift renderer against the shared Milestone 1 fixtures.
// This suite does not exercise SwiftUI views, the Rust bridge, or accessibility.
import A2UICore
import BasicCatalog
import Foundation
import OrderedJSON
import Testing

@MainActor
struct WireFixtureTests {
    // Read the original fixtures from the repository rather than copying them into the package.
    private static let session = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
        .appendingPathComponent("tests/session", isDirectory: true)

    @Test func exactFixturesDecode() throws {
        // Decode the repository bytes with the candidate's public wire parser.
        let form = try MessageParser().decode(jsonData: fixture("surface.json"))
        let update = try MessageParser().decode(jsonData: fixture("validation-update.json"))
        guard case .createSurface(let startup) = form, case .updateDataModel(let patch) = update else {
            Issue.record("Expected a startup surface followed by a model update")
            return
        }
        #expect(form.version == .v10)
        #expect(update.version == .v10)
        #expect(startup.surfaceID == patch.surfaceID)
        #expect(patch.path == "/status")
    }

    @Test func resolvesBindingAndEmitsActionBeforeApplyingPatch() async throws {
        // Strict processing checks the upstream catalog and the v1.0 envelope together.
        let processor = MessageProcessor(catalogs: BasicCatalog.allCatalogs, validationConfig: .strict)
        let (messages, outbound) = AsyncStream<RendererToAgentMessage>.makeStream()
        processor.outboundListener = { outbound.yield($0) }
        let expectedMessage = try JSONDecoder().decode(
            RendererToAgentMessage.self, from: fixture("action.json"))
        guard case .action(let expected) = expectedMessage else {
            Issue.record("Expected a renderer action fixture")
            return
        }

        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: fixture("surface.json")))
        let surface = try #require(processor.surfaceGroupModel[expected.surfaceID])
        let root = try #require(surface.nodeResolver.resolveTree())
        let children = root.children(for: "children")
        let field = try #require(children.first { $0.id == "reference" })
        let button = try #require(children.first { $0.id == expected.sourceComponentID })
        let binding: DataBinding<String> = try #require(field.dataBinding(for: "value"))
        let action = try #require(button.action(for: "action", userActivation: true))

        // Write through the same binding as the field, then trigger the action as the button does.
        binding.set("AB")
        #expect(surface.dataModel.get("/reference")?.stringValue == "AB")
        try action(metadata: nil)
        outbound.finish()
        var emitted: [RendererToAgentMessage] = []
        for await message in messages { emitted.append(message) }
        try #require(emitted.count == 1)
        guard case .action(let actual) = emitted[0] else {
            Issue.record("Expected a resolved action, got \(emitted[0])")
            return
        }
        #expect(actual.version == expected.version)
        #expect(actual.name == expected.name)
        #expect(actual.surfaceID == expected.surfaceID)
        #expect(actual.sourceComponentID == expected.sourceComponentID)
        #expect(actual.context == expected.context)

        // Apply the original patch on the same surface. The model keeps the renderer-owned draft.
        let patch = try fixture("validation-update.json")
        try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: patch))
        #expect(processor.surfaceGroupModel[expected.surfaceID] === surface)
        #expect(surface.dataModel.get("/reference")?.stringValue == "AB")
        guard case .updateDataModel(let update) = try MessageParser().decode(jsonData: patch) else {
            Issue.record("Expected the update fixture to contain a model patch")
            return
        }
        #expect(surface.dataModel.get("/status") == update.value)
    }

    @Test func sharedSessionKeepsTheSameFieldAndDraft() throws {
        // The shared fixture omits the checked document. Insert it only at the first mount.
        struct Step: Decodable { let batch: SessionBatch?; let rejected: Bool? }
        let steps = try JSONDecoder().decode([Step].self, from: sessionFile("form-cases.json"))
        let processor = MessageProcessor(catalogs: BasicCatalog.allCatalogs, validationConfig: .strict)
        var order = SessionOrder(id: 7)
        var mounts = 0
        var identity: ObjectIdentifier?
        var statuses: [String] = []
        for step in steps {
            guard let batch = step.batch else { #expect(step.rejected == true); continue }
            try order.accept(batch, back: false)
            if batch.mount != nil {
                mounts += 1
                try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: fixture("surface.json")))
            }
            let surface = try #require(processor.surfaceGroupModel["shared_form"])
            for message in batch.messages {
                if batch.mount == nil {
                    let draft: JSONValue = statuses.isEmpty ? .string("AB") : .string("ABC")
                    try surface.dataModel.setThrowing("/reference", value: draft)
                    #expect(message.dictionaryValue?["updateDataModel"]?.dictionaryValue?["path"]?.stringValue == "/status")
                    try processor.processMessages(message)
                    #expect(surface.dataModel.get("/reference") == draft)
                    statuses.append(try #require(surface.dataModel.get("/status")?.stringValue))
                } else {
                    try processor.processMessages(message)
                    identity = ObjectIdentifier(surface)
                }
            }
            #expect(identity == ObjectIdentifier(surface))
        }
        #expect(mounts == 1)
        #expect(order.sequence == 6)
        #expect(statuses == ["Enter at least three characters.", "Code accepted."])
    }

    @Test func sharedFaultsStopBeforeEffects() throws {
        // Simulate failed history with a Back operation on an empty native stack.
        struct Fault: Decodable { let name: String; let batches: [SessionBatch]; let expectedWrites: Int }
        let faults = try JSONDecoder().decode([Fault].self, from: sessionFile("faults.json"))
        for fault in faults {
            var order = SessionOrder(id: 7)
            var writes = 0
            for batch in fault.batches {
                do { try order.accept(batch, back: fault.name == "historyFailure") }
                catch { break }
                writes += batch.requests.filter { $0.kind == .storageSet }.count
            }
            #expect(order.stopped)
            #expect(writes == fault.expectedWrites)
            let next = try #require(fault.batches.first)
            #expect(throws: SessionOrder.Failure.self) { try order.accept(next, back: false) }
        }
    }

    private func fixture(_ path: String) throws -> Data {
        // Renderer messages live separately from the session event sequences.
        try sessionFile("fixtures/\(path)")
    }

    private func sessionFile(_ path: String) throws -> Data {
        // Resolve paths from the test source, not the runner's working directory.
        try Data(contentsOf: Self.session.appendingPathComponent(path))
    }
}

// Disposable catalog fixture probe: processes every page fixture with the pinned
// strict renderer and reports, per file, whether processing succeeds, which ids are
// reachable from root, and whether the button actions resolve. Informational lines
// go to stdout; failures go through Issue.record.
import A2UICore
import BasicCatalog
import Foundation
import OrderedJSON
import Testing

@MainActor
struct CatalogFixtureTests {
    // The fixture directory is supplied by the runner; default keeps local runs quiet.
    static let dir = ProcessInfo.processInfo.environment["TERTIUM_FIXTURE_DIR"] ?? ""

    @Test func fixturesProcessAndResolve() throws {
        guard !Self.dir.isEmpty else {
            Issue.record("Set TERTIUM_FIXTURE_DIR to the page fixture directory")
            return
        }
        let names = try FileManager.default.contentsOfDirectory(atPath: Self.dir)
            .filter { $0.hasSuffix(".json") }
            .sorted()
        for name in names where name.hasPrefix("page-") || name == "surface.json" {
            let url = URL(fileURLWithPath: Self.dir).appendingPathComponent(name)
            let data = try Data(contentsOf: url)
            let processor = MessageProcessor(catalogs: BasicCatalog.allCatalogs, validationConfig: .strict)
            do {
                try processor.processMessages(JSONDecoder().decode(JSONValue.self, from: data))
            } catch {
                Issue.record("\(name): strict processing failed: \(error)")
                continue
            }
            guard let surface = processor.surfaceGroupModel["catalog_check"] else {
                Issue.record("\(name): no surface named catalog_check after processing")
                continue
            }
            let tree = try #require(surface.nodeResolver.resolveTree())
            let children = tree.children(for: "children")
            var reachable: Set<String> = ["root"]
            reachable.formUnion(children.map(\.id))
            // Report every declared id that the resolved tree cannot reach.
            let declared = try JSONSerialization.jsonObject(with: data) as? [String: Any]
            if let envelope = declared?["createSurface"] as? [String: Any],
               let comps = envelope["components"] as? [[String: Any]] {
                let missing = comps.map { $0["id"] as? String ?? "?" }
                    .filter { !reachable.contains($0) }
                print("\(name): processed; root children: \(children.count); unreachable: \(missing)")
            } else {
                print("\(name): processed; root children: \(children.count)")
            }
            // The payload button must expose its event action to the host.
            if name.hasPrefix("page-"), let button = children.first(where: { $0.id == "button1" }) {
                let action = button.action(for: "action", userActivation: true)
                print("\(name): button1 action resolved: \(action != nil)")
            }
        }
    }
}
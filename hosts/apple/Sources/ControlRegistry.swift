// Adapt checked package schemas and Swift view factories to the upstream catalog API.
import A2UICore
import A2UIJSON
import A2UISwiftUI
import JSONSchema
import OrderedJSON
import SwiftUI

struct ControlAction {
    let source: String
    let name: String
    let context: [String: JSONValue]

    init(source: String, name: String, payload: some Encodable) throws {
        // Keep payloads typed in each package. Only the session boundary needs a dictionary.
        self.source = source
        self.name = name
        context = try JSONDecoder().decode([String: JSONValue].self, from: JSONEncoder().encode(payload))
    }
}

extension EnvironmentValues {
    // A presentation started during a theme change can inherit the old window scheme.
    @Entry var tertiumPreferredScheme: ColorScheme? = nil
    @Entry var tertiumAction: (@MainActor (ControlAction) -> Void)? = nil
}

@MainActor enum ControlRegistry {
    typealias Factory = @MainActor (String, Node) -> AnyView

    static func load(_ factories: [Factory]) throws -> [Catalog<ComponentImplementation>] {
        // The generator indexes distinct source files, not individual views.
        guard let resource = Bundle.main.url(forResource: "control-catalogs", withExtension: "json") else {
            throw CatalogError.missingResource
        }
        let packages = try JSONDecoder().decode([Package].self, from: Data(contentsOf: resource))
        return try packages.map { package in
            let catalog = package.catalog
            let implementations = try package.entries.map { name, index in
                guard factories.indices.contains(index), let definition = catalog.components[name] else {
                    throw CatalogError.missingControl
                }
                let factory = factories[index]
                let schema = try Schema(rawSchema: definition, context: A2UISchemaRegistry.makeContext())
                return ComponentImplementation(name: name, schema: schema) { node -> AnyView in
                    factory(name, node)
                }
            }
            return Catalog(id: catalog.catalogId, protocolVersion: catalog.protocolVersion,
                           components: implementations)
        }
    }

    private enum CatalogError: Error { case missingResource, missingControl }
    private struct Package: Decodable {
        let catalog: Document
        let entries: [String: Int]
    }
    private struct Document: Decodable {
        let catalogId: String
        let protocolVersion: String
        let components: [String: JSONValue]
    }
}

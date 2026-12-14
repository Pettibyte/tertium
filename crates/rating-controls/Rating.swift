// Submit the bound rating through the generated host's generic action sink.
import A2UICore
import OrderedJSON
import SwiftUI

@MainActor enum Rating {
    static func view(_ name: String, node: Node) -> AnyView {
        // This package exports a single component.
        AnyView(RatingView(node: node))
    }
}

private struct RatingView: View {
    let node: Node
    @Environment(\.tertiumAction) private var dispatch

    private struct Rated: Encodable { let value: Double }
    private struct Choice: Identifiable { let id: String; let label: String }

    private var choices: [Choice] {
        // Resolve dynamic labels the same way as other A2UI nested properties.
        (node.array(for: "actions") ?? []).compactMap { item in
            guard let fields = (item as? ResolvedDictionary)?.storage,
                  let name = fields["name"] as? String,
                  let label = (fields["label"] as? DataBinding<String>)?.value,
                  !label.isEmpty else { return nil }
            return Choice(id: name, label: label)
        }
    }

    var body: some View {
        // Do not submit a default value while the binding is unresolved.
        if let json = node.jsonValue(for: "value"),
           let bytes = try? JSONEncoder().encode(json),
           let value = try? JSONDecoder().decode(Double.self, from: bytes) {
            HStack {
                Text(value.formatted())
                ForEach(choices) { choice in
                    Button(choice.label) {
                        if let action = try? ControlAction(source: node.id, name: choice.id, payload: Rated(value: value)) {
                            dispatch?(action)
                        }
                    }
                }
            }
        }
    }
}

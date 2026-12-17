// Render Tertium catalog containers and data grids using native SwiftUI views.
import A2UICore
import A2UISwiftUI
import OrderedJSON
import SwiftUI

@MainActor enum TertiumControls {
    static func view(_ name: String, node: Node) -> AnyView {
        // Only this package knows its component names and SwiftUI views.
        switch name {
        case "VisibilityContainer": AnyView(VisibilityContainer(node: node))
        case "Sheet": AnyView(TertiumSheet(node: node))
        case "DataGrid": AnyView(TertiumDataGrid(node: node))
        default: AnyView(EmptyView())
        }
    }
}

private struct TertiumSheet: View {
    let node: Node
    @Environment(\.tertiumAction) private var dispatch
    @Environment(\.tertiumPreferredScheme) private var preferredScheme
    private struct Dismiss: Encodable {}

    private func requestDismissal() {
        // Only the controller changes open. A successful save needs no dismissal event.
        guard node.bool(for: "open") == true, node.bool(for: "dismissible") == true,
              let name = node.dictionary(for: "dismiss")?["name"] as? String,
              let action = try? ControlAction(source: node.id, name: name, payload: Dismiss()) else { return }
        dispatch?(action)
    }

    var body: some View {
        // Read the binding here so model changes invalidate the presenting view.
        let open = node.bool(for: "open") == true
        Color.clear.frame(width: 0, height: 0)
            .sheet(isPresented: Binding(get: { open }, set: { if !$0 { requestDismissal() } })) {
                sheetContent
            }
    }

    #if os(macOS)
    // A native system modal with a content header: the title and the single
    // dismiss target sit at the top of the panel, where the old toolbar slot
    // could not put them. The width mirrors the Web sheet's 30rem panel.
    private var sheetContent: some View {
        let enabled = node.bool(for: "dismissible") == true
        let dismissLabel = (node.dictionary(for: "dismiss")?["label"] as? DataBinding<String>)?.value ?? ""
        return VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text(node.string(for: "title") ?? "").font(.headline)
                Spacer()
                Button(dismissLabel) { requestDismissal() }.disabled(!enabled)
            }
            .padding()
            Divider()
            ScrollView {
                if let child = node.child(for: "child") {
                    ComponentNodeView(node: child).padding()
                }
            }
        }
        .frame(width: 480)
        .frame(minHeight: 300, maxHeight: 560)
        .preferredColorScheme(preferredScheme)
        .interactiveDismissDisabled(!enabled)
    }
    #else
    // iOS keeps its native card sheet with the dismissal in the navigation bar.
    private var sheetContent: some View {
        let enabled = node.bool(for: "dismissible") == true
        let dismissLabel = (node.dictionary(for: "dismiss")?["label"] as? DataBinding<String>)?.value ?? ""
        return NavigationStack {
            ScrollView {
                if let child = node.child(for: "child") {
                    ComponentNodeView(node: child).padding()
                }
            }
            .navigationTitle(node.string(for: "title") ?? "")
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(dismissLabel) { requestDismissal() }.disabled(!enabled)
                }
            }
        }
        .preferredColorScheme(preferredScheme)
        .interactiveDismissDisabled(!enabled)
    }
    #endif
}

private struct VisibilityContainer: View {
    let node: Node

    var body: some View {
        // Hidden children leave layout and focus, but their drafts stay in the model.
        if node.bool(for: "visible") == true, let child = node.child(for: "child") {
            ComponentNodeView(node: child)
        }
    }
}

struct TertiumDataGrid: View {
    let node: Node
    @Environment(\.tertiumAction) private var dispatch
    @State private var wide = false
    @FocusState private var focus: Focus?

    var body: some View {
        // Reflow by the space available to the control, not by device model.
        if let model: Model = decode(node.jsonValue(for: "data")) {
            VStack(alignment: .leading, spacing: 8) {
                Text(model.title).font(.headline).accessibilityAddTraits(.isHeader)
                if wide { table(model) } else { cards(model) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .onGeometryChange(for: Bool.self, of: { $0.size.width >= 640 }) { next in
                guard wide != next else { return }
                let previous = focus
                wide = next
                if let previous {
                    // Reapply the same row/action after SwiftUI changes the layout.
                    DispatchQueue.main.async { if focus == nil { focus = previous } }
                }
            }
            .focusable()
            .focused($focus, equals: .grid)
            .onChange(of: model.rows.map(\.id)) { _, ids in
                if case .action(let row, _) = focus, !ids.contains(row) { focus = .grid }
            }
        }
    }

    private func table(_ model: Model) -> some View {
        // Preserve the field order and expose each column heading to accessibility.
        Grid(alignment: .leading, horizontalSpacing: 12, verticalSpacing: 4) {
            GridRow {
                Text("")
                ForEach(model.fields) { field in
                    Text(field.label).bold().accessibilityAddTraits(.isHeader)
                }
            }
            ForEach(model.rows) { row in
                GridRow {
                    Text(row.label).bold()
                    ForEach(model.fields) { field in Text(row.text(for: field.id)) }
                    actions(row)
                }
            }
        }
        .accessibilityIdentifier("tertium-grid-wide")
    }

    private func cards(_ model: Model) -> some View {
        // Narrow layouts show summary fields with their labels, in the same order.
        VStack(alignment: .leading, spacing: 8) {
            ForEach(model.rows) { row in
                VStack(alignment: .leading, spacing: 4) {
                    Text(row.label).bold()
                    ForEach(model.fields.filter(\.summary)) { field in
                        Text("\(field.label): \(row.text(for: field.id))")
                    }
                    actions(row)
                }
                .padding(8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(.quaternary, in: .rect(cornerRadius: 8))
                .accessibilityElement(children: .contain)
            }
        }
        .accessibilityIdentifier("tertium-grid-narrow")
    }

    private func actions(_ row: Model.Row) -> some View {
        // The renderer resolves nested label bindings before this view reads them.
        let actions = (node.array(for: "actions") ?? []).compactMap { value -> Action? in
            guard let fields = (value as? ResolvedDictionary)?.storage,
                  let name = fields["name"] as? String,
                  let label = (fields["label"] as? DataBinding<String>)?.value,
                  !label.isEmpty else { return nil }
            return Action(id: name, label: label)
        }
        return HStack {
            ForEach(actions) { action in
                Button {
                    if let event = try? ControlAction(source: node.id, name: action.id, payload: Selected(row_id: row.id)) {
                        dispatch?(event)
                    }
                } label: {
                    Text(action.label).frame(minHeight: 44)
                }
                .accessibilityLabel("\(action.label): \(row.label)")
                .focused($focus, equals: .action(row.id, action.id))
            }
        }
    }

    private struct Selected: Encodable { let row_id: String }
    private enum Focus: Hashable { case grid, action(String, String) }
    private struct Action: Identifiable { let id: String; let label: String }

    private struct Model: Decodable {
        let title: String
        let fields: [Field]
        let rows: [Row]

        struct Field: Decodable, Identifiable { let id: String; let label: String; let summary: Bool }
        struct Row: Decodable, Identifiable {
            let id: String
            let label: String
            let cells: [Cell]
            struct Cell: Decodable { let field_id: String; let text: String }

            func text(for field: String) -> String {
                // A row can omit a display value for a field.
                cells.first(where: { $0.field_id == field })?.text ?? ""
            }
        }
    }
}

private func decode<Value: Decodable>(_ json: JSONValue?) -> Value? {
    // The compiler checked the binding shape. A missing value still yields no view.
    guard let json, let bytes = try? JSONEncoder().encode(json) else { return nil }
    return try? JSONDecoder().decode(Value.self, from: bytes)
}

# Create a custom control

Create a `DataGrid` that shows cards in a narrow space and a table in a wide space. The page declares the fields and row action once. Each renderer chooses the layout from the width available to the control, not from the device type.

> This tutorial sketches the Tertium extension API. The catalog and A2UI page show the wire format. Renderer registration and generated types are proposed, not implemented.

Use the Basic Catalog first. A custom control adds a new catalog entry without changing A2UI or replacing a standard control. This example uses an app-owned `DataGrid` to show the process. The same control can show holdings, an approval queue, or a task list. The planned Tertium `DataGrid` can use the same pattern.

## 1. Define the control contract

Keep the catalog and renderer sources together. This tree shows the proposed layout for the renderer families in the [Tertium concept](../CONCEPT.md). Add only the implementations for the renderers your app targets.

```text
controls/data-grid/
├── catalog.json
├── react/DataGrid.tsx
├── lit/data-grid.ts
├── angular/data-grid.component.ts
├── compose/DataGrid.kt
├── swiftui/DataGrid.swift
├── flutter/data_grid.dart
├── winui/DataGrid.xaml
├── winui/DataGrid.xaml.cs
└── gtk4/data_grid.rs
```

This guide shows code for React, Compose, and SwiftUI. Lit and Angular are alternate Web renderers. SwiftUI can share an implementation across Apple targets. Flutter is an interoperability option, and WinUI 3 and GTK4 are planned desktop renderers. The tree does not imply current support.

Create `controls/data-grid/catalog.json` using the [A2UI v1.0 catalog definition schema](https://a2ui.org/specification/v1.0/schemas/#catalog_definition.json). This is the standard A2UI format, not a Tertium-specific format:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://example.com/catalogs/data-grid/v1/catalog.json",
  "catalogId": "https://example.com/catalogs/data-grid/v1/catalog.json",
  "protocolVersion": "1.0",
  "components": {
    "DataGrid": {
      "type": "object",
      "properties": {
        "component": { "const": "DataGrid" },
        "data": { "$ref": "common_types.json#/$defs/DataBinding" },
        "openEvent": { "type": "string", "minLength": 1 }
      },
      "required": ["component", "data", "openEvent"]
    }
  },
  "$defs": {
    "anyComponent": { "oneOf": [{ "$ref": "#/components/DataGrid" }] },
    "anyFunction": { "not": {} }
  }
}
```

The catalog ID identifies the contract. The renderer does not download it from that URL. This minimal schema checks that `data` is a binding. It does not check the shape of the value at that path. Tertium needs a typed binding contract for that check:

| Resolved value | Contract |
| --- | --- |
| `data` | A title, an ordered list of columns, and a list of rows. |
| Column | A stable `id`, a localized `label`, and a `summary` flag for cards. |
| Row | A stable `id`, a localized `openLabel`, and `cells` keyed by column ID. |
| `openEvent` | The page action to dispatch with `{ "rowId": "…" }` when a user opens a row. |

Treat the table and card layouts as views of the same data. Rust supplies the data and handles the action. The renderer does not load records or decide where the action navigates.

## 2. Reference the control on a page

Create `app/holdings.t.json`:

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "holdings",
    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
    "components": [
      { "id": "root", "component": "Column", "children": ["holdings_grid"] },
      {
        "id": "holdings_grid",
        "component": "DataGrid",
        "@catalogId": "https://example.com/catalogs/data-grid/v1/catalog.json",
        "data": { "@path": "/holdings" },
        "openEvent": "open_holding"
      }
    ],
    "dataModel": {
      "holdings": {
        "title": "Holdings",
        "columns": [
          { "id": "name", "label": "Holding", "summary": true },
          { "id": "value", "label": "Current value", "summary": true },
          { "id": "cost", "label": "Cost basis", "summary": false }
        ],
        "rows": [
          {
            "id": "fund_42",
            "openLabel": "Open Index Fund",
            "cells": { "name": "Index Fund", "value": "$1,240.00", "cost": "$1,000.00" }
          }
        ]
      }
    }
  }
}
```

`@catalogId` selects the custom `DataGrid`. The `Column` still comes from the Basic Catalog. Replace the sample data with values from your controller when you connect a real data source. Put an `open_holding` action method that takes `row_id: String` in `app/holdings.t.rs`. The action adapter maps the JSON key `rowId` to the Rust argument `row_id`. Declare the page access policy as in [Routing](routing.md).

## 3. Implement the views

The examples start after the renderer adapter resolves the `data` binding. `GridData` represents the typed values in the table above. The adapter supplies `onOpen`, which emits the named A2UI event with the row ID. A width of 640 is an example threshold in each platform’s logical units.

### React

Render a semantic HTML table at wide widths. At narrow widths, show summary cards. The adapter supplies `width` in CSS pixels from a container measurement, such as a `ResizeObserver` on the grid wrapper.

```tsx
export function DataGrid({ data, width, onOpen }: {
  data: GridData;
  width: number;
  onOpen: (rowId: string) => void;
}) {
  const open = (row: GridRow) => (
    <button type="button" onClick={() => onOpen(row.id)}>{row.openLabel}</button>
  );

  if (width < 640) {
    return <ul aria-label={data.title}>
      {data.rows.map(row => <li key={row.id}><article>
        <dl>{data.columns.filter(col => col.summary).map(col =>
          <div key={col.id}><dt>{col.label}</dt><dd>{row.cells[col.id]}</dd></div>
        )}</dl>
        {open(row)}
      </article></li>)}
    </ul>;
  }

  return <table>
    <caption>{data.title}</caption>
    <thead><tr>
      {data.columns.map(col => <th key={col.id} scope="col">{col.label}</th>)}
      <th scope="col"><span className="visually-hidden">Actions</span></th>
    </tr></thead>
    <tbody>{data.rows.map(row => <tr key={row.id}>
      {data.columns.map(col => <td key={col.id}>{row.cells[col.id]}</td>)}
      <td>{open(row)}</td>
    </tr>)}</tbody>
  </table>;
}
```

Supply the `visually-hidden` utility in the control stylesheet. Localize the **Actions** header in a real app.

### Jetpack Compose

Use `BoxWithConstraints` to measure the space. Compose builds cards or aligned rows with a header. The wide branch is a visual table, not a built-in table widget.

```kotlin
@Composable
fun DataGrid(data: GridData, onOpen: (String) -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 640.dp
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Text(data.title, Modifier.semantics { heading() })
            if (wide) Row {
                data.columns.forEach { col ->
                    Text(col.label, Modifier.weight(1f).semantics { heading() })
                }
                Spacer(Modifier.weight(1f))
            }
            data.rows.forEach { row ->
                key(row.id) {
                    if (wide) Row(verticalAlignment = Alignment.CenterVertically) {
                        data.columns.forEach { col ->
                            val value = row.cells[col.id].orEmpty()
                            Text(value, Modifier.weight(1f).semantics {
                                contentDescription = "${col.label}: $value"
                            })
                        }
                        Button({ onOpen(row.id) }, Modifier.weight(1f)) { Text(row.openLabel) }
                    } else Card(Modifier.fillMaxWidth()) {
                        Column(Modifier.padding(12.dp)) {
                            data.columns.filter { it.summary }.forEach { col ->
                                Text("${col.label}: ${row.cells[col.id].orEmpty()}")
                            }
                            Button({ onOpen(row.id) }) { Text(row.openLabel) }
                        }
                    }
                }
            }
        }
    }
}
```

### SwiftUI

Use a SwiftUI `Grid` for the wide view and a stack of cards for the narrow view. In this sketch, the adapter passes the available width in points. `GridRow` below is the SwiftUI layout primitive.

```swift
struct DataGrid: View {
    let data: GridData
    let width: CGFloat
    let onOpen: (String) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(data.title).accessibilityAddTraits(.isHeader)
            if width >= 640 {
                Grid(alignment: .leading) {
                    GridRow {
                        ForEach(data.columns, id: \.id) { col in
                            Text(col.label).accessibilityAddTraits(.isHeader)
                        }
                    }
                    ForEach(data.rows, id: \.id) { row in
                        GridRow {
                            ForEach(data.columns, id: \.id) { col in
                                let value = row.cells[col.id] ?? ""
                                Text(value).accessibilityLabel(Text("\(col.label): \(value)"))
                            }
                            Button(row.openLabel) { onOpen(row.id) }
                        }
                    }
                }
            } else {
                ForEach(data.rows, id: \.id) { row in
                    VStack(alignment: .leading) {
                        ForEach(data.columns.filter { $0.summary }, id: \.id) { col in
                            Text("\(col.label): \(row.cells[col.id] ?? "")")
                        }
                        Button(row.openLabel) { onOpen(row.id) }
                    }
                    .padding(12)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(.thinMaterial, in: RoundedRectangle(cornerRadius: 8))
                }
            }
        }
    }
}
```

## 4. Register and test the control

Register the same catalog ID and `DataGrid` name with each renderer. In the proposed build, Tertium generates the host registration from the control package. Each adapter resolves and checks the properties, then passes them to its view. The build reports the screen, control, and target if an implementation is missing. Do not edit a generated platform project to register a control.

The view examples are not complete renderer adapters. The pinned SDK must support catalog registration and the required A2UI version. The prototype’s Compose integration did not prove v1.0 support in AndroidX. Test that integration before treating the example as portable.

Test the same page on all targets:

1. Open it at a wide width. Check that the table shows all three fields.
2. Narrow the available space. Check that the card shows Holding and Current value in that order.
3. Open the row from each view. Check that both send `open_holding` with `rowId: "fund_42"`.
4. Resize with focus on the row action. Check that focus stays with the row or moves to a predictable fallback.
5. Check that a keyboard and screen reader can identify the fields and open the row.

These examples use a small list. Add paging or lazy rendering for large datasets. The custom control still needs to preserve action identity, reading order, and focus across layout changes.

## Support Lit and Angular

Keep the same catalog, page, and Rust action. Add a renderer registration for each Web host you support. A React component does not run directly in Lit or Angular. To share the Web implementation, build the view as an [A2UI universal Web Component](https://a2ui.org/guides/authoring-universal-components/) and register it in Lit, React, and Angular. The Compose and SwiftUI implementations do not change.

See [How to define an A2UI catalog](https://a2ui.org/guides/defining-a-catalog/) for the upstream schema and registration model.

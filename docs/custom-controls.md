---
title: "Create a custom control"
nav_order: 140
---

# Create a custom control

A custom control adds a new catalog entry without changing A2UI or replacing a standard control. The shipped workflow: declare the control in Rust with `#[derive(Control)]`, implement its Web, iOS, and macOS renderers beside the declaration, and export the catalog from your app. The build registers the renderers and checks every use on a screen.

The [rating-controls crate](https://github.com/Pettibyte/tertium/blob/main/crates/rating-controls) is the complete minimal example, and the shipped Tertium controls — `VisibilityContainer`, `DataGrid`, and `Sheet` — use the same pattern. This guide follows the rating control: a bound number with named submit actions.

## 1. Declare the control

A control package is an ordinary Cargo crate. The declaration and both renderers live together:

```text
rating-controls/
├── Cargo.toml
├── src/lib.rs      # the control declaration
├── rating.tsx      # Web renderer
├── Rating.swift    # SwiftUI renderer
└── tests/package.rs
```

Declare the control in Rust. Field types describe the wire contract:

```rust
//! Independent catalog for the generated-app tests. Neither host knows its name.

use tertium::PageModel;
use tertium_controls::{Binding, Control, NamedAction};

#[allow(dead_code)]
#[derive(PageModel)]
struct Rated {
    value: f64,
}

#[allow(dead_code)]
#[derive(Control)]
#[control(web = "rating.tsx", ios = "Rating.swift", macos = "Rating.swift")]
struct Rating {
    value: Binding<f64>,
    actions: Vec<NamedAction<Rated>>,
}

tertium_controls::catalog!("https://example.org/rating/catalog.json", [Rating]);
```

| Field type | Meaning |
| --- | --- |
| `Binding<T>` | A required data path that resolves to `T`. |
| `Dynamic<T>` | A literal, a binding, or a function result of the A2UI dynamic type. |
| `NamedAction<T>` | A named renderer action with a dynamic label and a typed event payload. |
| `ComponentId` | A reference to a single child component. |
| `ChildList` | A list of child IDs or a repeated template. |

The derive builds the A2UI schema and the compiler metadata from the same declaration. The generated schema for this control is:

```json
{
  "type": "object",
  "required": ["component", "value", "actions"],
  "properties": {
    "component": { "const": "Rating" },
    "value": { "$ref": "common_types.json#/$defs/DataBinding" },
    "actions": { "type": "array", "items": { "$ref": "#/$defs/NamedAction" } }
  }
}
```

Renderer paths are relative to the declaring package, and every target your app builds needs an entry. A control without an iOS Swift implementation fails the iOS build, and one without a macOS entry fails the macOS build. The crate needs no JavaScript or Swift build settings of its own: the renderers import the packages the generated host provides.

## 2. Add the package to your app

Add the crate as a dependency, and return its catalog from the app root. The starter's `catalogs()` returns an empty list; replace it:

```toml
[dependencies]
rating-controls = { path = "../rating-controls" }
```

```rust
/// Additional packages beyond the standard controls.
pub fn catalogs() -> Vec<tertium::Value> {
    vec![rating_controls::catalog()]
}
```

## 3. Reference the control on a page

The screen selects the control's catalog and binds the declared properties. The `@catalogId` picks the custom control; every other component on the surface can still come from the Basic Catalog:

```json
{
  "id": "rating",
  "component": "Rating",
  "@catalogId": "https://example.org/rating/catalog.json",
  "value": { "@path": "/rating" },
  "actions": [
    { "name": "set_zero", "label": "Reset" }
  ]
}
```

Each action name the screen declares must exist as a Rust page method with a matching payload. The rating control dispatches the selected action with the bound `Rated` payload, so the controller declares:

```rust
/// The Rating control dispatches the selected action with the bound value.
fn set_zero(ctx: ActionContext<Form>, value: f64) {
    ctx.update(|form| {
        form.rating = value;
        form.status = format!("Rated {value}");
    });
}
```

The build reports the screen, control, and action when something is missing. A screen action with no Rust method fails with:

```text
ttm: route /: app/index.t.json: component "rating" (https://example.org/rating/catalog.json, Rating): action "set_zero": unknown Rust action "set_zero"
```

Action payloads use the Rust field names as JSON keys, unchanged. The shipped `DataGrid` row events carry `row_id`, so the renderer dispatches `{ "row_id": "…" }` and the Rust method takes `row_id: String`. There is no name translation between the wire and Rust.

## 4. Implement the renderers

The Web renderer is a React component registered with `@a2ui/react`. It checks the resolved properties and dispatches named actions with the typed context. The control crate carries no JavaScript dependencies; the generated host supplies `@a2ui/react`, `@a2ui/web_core`, and `zod`:

```tsx
/** Submit the bound rating with the selected action. The generated host supplies the session. */
import { createComponentImplementation } from '@a2ui/react';
import { DataBindingSchema, dynamicString } from '@a2ui/web_core/v1_0';
import { z } from 'zod';

export default createComponentImplementation({
  name: 'Rating',
  schema: z.object({
    value: DataBindingSchema,
    actions: z.array(z.object({ name: z.string(), label: dynamicString() })),
  }),
}, ({ props, context }) => {
  // Do not submit an unresolved binding or substitute a default rating.
  const value = z.number().safeParse(props.value);
  if (!value.success) return null;
  return <div>
    <output>{value.data}</output>
    {props.actions.map(({ name, label }) => typeof label === 'string' && label && (
      <button key={name} type="button" onClick={() => {
        void context.dispatchAction({ name, context: { value: value.data } });
      }}>{label}</button>
    ))}
  </div>;
});
```

The iOS and macOS renderer is a SwiftUI view factory in the package's Swift file; one platform-neutral file serves both Apple targets. The generated host registers every factory from the control catalog:

```swift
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
```

For a larger working reference, the shipped [DataGrid renderer](https://github.com/Pettibyte/tertium/blob/main/hosts/web/src/react/data-grid.tsx) presents one bound grid model as a table at wide widths and summary cards at narrow widths, measures with a `ResizeObserver` at a 640-pixel threshold, and preserves focus across the layout change. Its SwiftUI twin lives in [TertiumControls.swift](https://github.com/Pettibyte/tertium/blob/main/crates/tertium-controls/TertiumControls.swift).

## 5. Test the control

1. Run the package's own tests. The rating crate's tests check that the declaration is self-contained: renderer paths resolve inside the package, and the catalog schema matches the declared bindings and events.
2. Run the app on Web. Check that the control renders the bound value, and that each declared action reaches its Rust method with the typed payload.
3. Break a binding on purpose, for example point `value` at a string field, and check that the build rejects the screen.
4. Run the iOS Simulator build and the macOS build, and repeat checks 2 and 3.
5. For a layout-adaptive control, check that focus and reading order survive a width change, as the DataGrid tests do.

## Limits

The wired renderers are Web (React) and Apple (SwiftUI, one file for iOS and macOS). There is no Android host yet, and Lit, Angular, Flutter, WinUI, and GTK need their own host integration before they can render a Tertium control. The Web host pins `@a2ui/react` and `@a2ui/web_core` at 0.17; a control package must target the pinned SDKs.

## References

- [rating-controls](https://github.com/Pettibyte/tertium/blob/main/crates/rating-controls): the complete minimal package, declaration, renderers, and tests.
- [tertium-controls](https://github.com/Pettibyte/tertium/blob/main/crates/tertium-controls/src/lib.rs): the shipped control declarations and the `catalog!` export.
- [DataGrid renderer](https://github.com/Pettibyte/tertium/blob/main/hosts/web/src/react/data-grid.tsx): an adaptive layout with focus preservation.
---
title: "Lay out a page"
nav_order: 130
---

# Lay out a page

Start with the A2UI Basic Catalog. Tertium does not change standard controls. A `Row` stays horizontal, and a `Column` stays vertical. Use the same layout declaration on Web, Android, iOS, and macOS.

## Basic Catalog primitives

| Primitive | Use it for | Main properties |
| --- | --- | --- |
| `Row` | A horizontal group that does not wrap onto new rows. | `children`, `justify`, `align` |
| `Column` | A vertical stack, such as a form. | `children`, `justify`, `align` |
| `List` | A collection laid out along one axis. | `children`, `direction` (`vertical` or `horizontal`), `align` |
| `Card` | A visual group with one child. Use a `Column` inside it for multiple elements. | `child` |
| `Divider` | A line between sections. | `axis` (`horizontal` or `vertical`) |
| `Tabs` | Alternate panels in the same page. | `tabs`, each with a `title` and `child` |
| `Modal` | Content that opens over the current page. | `trigger`, `content` |

Put each component in the surface’s `components` list. Refer to children by ID. For `Row`, `Column`, and `List`, `children` can also use an A2UI `ChildList` template to repeat a subtree from a data list.

In `Row` and `Column`, `justify` controls placement along the main axis and `align` controls alignment across it. Supported children can use `weight` to share extra space on the main axis. `weight` does not set a gap, enable wrapping, or switch direction.

For a worked example of a `Column`, see [Create your first page](pages.md). See the [A2UI Basic Catalog guide](https://a2ui.org/specification/v1.0-basic-catalog-implementation-guide/) for the full property reference.

## Control a Tertium sheet from Rust

Use `Sheet` when an action must finish before a form closes. The Web host presents a bottom sheet below 48rem and a side sheet on wider screens. The iOS and macOS hosts use a native sheet.

```json
{
  "id": "add_sheet",
  "component": "Sheet",
  "@catalogId": "https://tertium.dev/catalogs/tertium/v1/catalog.json",
  "open": { "@path": "/adding" },
  "dismissible": { "@path": "/can_dismiss" },
  "title": { "@path": "/labels/add" },
  "dismiss": { "name": "cancel_add", "label": { "@path": "/labels/cancel" } },
  "child": "location_form"
}
```

The controller sets `adding` to open or close the sheet. `location_form` is the ID of a child component on the same surface. Bind the title and dismissal label to translated text.

A user dismissal requests `cancel_add` with no arguments. In that action, clear the draft and set `adding` to false. During a write, set `can_dismiss` to false. If the write fails, restore dismissal and show the error. On success, set `adding` to false. This does not send a second dismissal action.

To reset drafts on close, group the open flag and input values under one top-level model field, such as `editor`. Bind to `/editor/open` and `/editor/draft`. Replace `editor` with its closed default on dismissal. This sends the whole group, even if Rust never saw the renderer’s draft. Keep the pending flag separate so locking the sheet does not overwrite input.

## Proposed Tertium `FlexBox`

`FlexBox` is a custom layout container under consideration, not a v1 commitment. It follows [Jetpack Compose FlexBox](https://developer.android.com/develop/adaptive-apps/guides/flexbox) by treating direction and wrapping as separate properties. It does not change the Basic Catalog or require a change to the A2UI protocol.

| Property | Values | Behavior |
| --- | --- | --- |
| `children` | A2UI `ChildList`, required. | Child IDs or a list template. The resolved order is the reading and keyboard traversal order. |
| `direction` | `row` (default) or `column`. | Sets the main axis. A row places items side by side. A column places items top to bottom. |
| `wrap` | `nowrap` (default) or `wrap`. | `nowrap` keeps a single line. `wrap` starts a new line if the next item does not fit. |

For example, arrange a few filter controls in a row and let them wrap:

```json
{
  "id": "filters",
  "component": "FlexBox",
  "@catalogId": "https://example.com/catalogs/tertium-layout/v1/catalog.json",
  "children": ["date_filter", "status_filter", "apply_filters"],
  "direction": "row",
  "wrap": "wrap"
}
```

The catalog ID is illustrative. Define the three child components separately in the same surface. See [Create a custom control](custom-controls.md) for how catalog entries and renderers fit together.

With `direction: row`, wrapping adds rows below. With `direction: column`, wrapping adds columns beside the first one. Column wrapping needs a bounded height. Wrapping uses the space available to the container, not the device type. It does not switch a row into a column or force each item to become full width. Put sections that must span the page outside the `FlexBox` in the enclosing `Column`.

The initial proposal does not include reverse order, per-item sizing, or breakpoint rules. `FlexBox` does not add scrolling or lazy rendering. It is for small groups of controls, not large collections. If the container reflows, the renderer must preserve child identity and focus.

# V2 brainstorm: Build A2UI controls in Rust

> **Out of scope for v1.** This document records an idea, not a roadmap commitment or an implementation plan.

V1 uses bundled A2UI screens. Rust can change data and select layouts that the screen already declares. This idea lets Rust define new controls and compose layouts at runtime, such as a form based on record metadata.

## Separate control definitions from binding

A generator can read the [pinned A2UI schemas and Basic Catalog](../vendor/a2ui/README.md) and produce Rust structs and enums that mirror the wire format. These types describe controls, their properties, and their actions. For example, a text property can contain a literal or a binding such as `{"@path":"/reference"}`. The adapter can serialize the generated types to JSON at the host boundary, just as it reads bundled descriptions today.

Serialization alone does not give Rust access to user edits. The binding points to a value in the renderer's data model, not to a live Rust field. The host adapter handles the return path and routes events to Rust handlers. The generated structs do not own state or store callbacks.

## Binding options

| Option | How it works | Pros | Cons |
| --- | --- | --- | --- |
| **Actions with typed inputs** | The renderer owns the draft. An action such as **Submit** sends the current bound values in its context. The adapter decodes the context into a Rust input type. Rust returns patches for status, errors, or deliberate resets. | Reuses the v1 flow. Keeps typing local and avoids a second copy of the draft. | Rust does not see unsent changes. It cannot use them to drive dependent controls or validate each edit. |
| **Shared state bag** | The adapter exchanges changes for selected paths in a per-surface dictionary of JSON values. For synchronized fields, Rust owns the accepted value and the renderer holds the local draft. | Supports fields that the app discovers at runtime. The adapter does not need a Rust struct for each form. | Path and type errors appear at runtime. The adapter needs rules for stale edits, patch echoes, and conflicts with pending drafts. |
| **Typed view model with change events** | The app defines a Rust view model. Typed bindings map its fields to A2UI paths. The adapter reports edits for selected fields, and Rust returns the resulting model patches. | Makes field types explicit and keeps validation and dependent behavior in Rust. | Requires more mapping and synchronization code. It needs renderer hooks that can report edits at the required time. |

The state bag works best as a dictionary keyed by model path, not by control ID. Two controls can bind to the same value. The adapter can use a dictionary at the boundary without making it the public Rust API. Neither the state bag nor the typed view model guarantees that every renderer reports edits. A host can use renderer hooks where available or explicit actions where the catalog supports them.

## Recommendation

Start with generated types for a small subset of the Basic Catalog and use actions with typed inputs. This separates two questions: whether Rust can build the screen, and whether Rust needs to see edits before submission. Add typed change events only for fields with a clear need, such as a choice that changes which fields appear. Keep the state bag as an adapter detail or an option for forms with fields discovered at runtime.

The [validation form](../samples/validation-form/README.md) offers a first prototype. In this prototype, Rust builds the same `TextField` and **Check code** button with generated types. The renderer edits `/reference` locally and sends its value in the `check_reference` action context. The Rust handler validates the value and returns an `updateDataModel` patch for `/status`. The patch leaves the input draft intact.

A second prototype can add controls in response to an action. It sends `updateComponents` for the affected component definitions and child references. Stable component IDs and model paths help preserve drafts and focus for controls that remain on screen. Each target renderer needs a test for that behavior.

If the app later needs live synchronization, the adapter can start with commit events or short delays between batches of edits. It needs to validate incoming paths and types, reject events for old surfaces, and distinguish renderer edits from Rust patches. An older Rust response must not overwrite a newer local draft.

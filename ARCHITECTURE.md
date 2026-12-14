# Tertium architecture: Milestones 1–5

Tertium builds a Web app from A2UI screens and Rust controllers. Rust runs as WebAssembly (WASM) on the browser main thread. The upstream A2UI React renderer shows the screens in the DOM. The app does not need a server to process actions.

Milestone 1 proved the action and update flow. Milestone 2 added `ttm`, source checks, and generated registration. Milestone 3 added page instances, async work, snapshot recovery, lifecycle, and local storage. Milestone 4 added typed routes, a Web drawer, route access checks, and direct links. Milestone 5 added catalog extensions, a shared Web theme, and a localized portfolio sample. The [subsequent refactor](docs/M1-M5-improvements.md#decision-record) removed snapshot recovery.

## Parts and responsibilities

| Part | Responsibility | Source |
| --- | --- | --- |
| App sources | A `.t.json` file defines a screen and its bindings. The paired `.t.rs` file defines its model and actions. | [Validation form](samples/validation-form/app), [Approval sample](samples/approval-list/app), [Portfolio sample](samples/portfolio/) |
| CLI and compiler | `ttm` discovers pages. It checks screens against the pinned schemas and Rust contracts, then generates route and page wiring. | [CLI](crates/tertium-cli/src/main.rs), [Templates](crates/tertium-cli/templates/), [Compiler](crates/tertium-compiler/src) |
| Rust authoring API | `PageModel` describes field types. `#[tertium::page]` generates metadata and typed wrappers. `ActionContext` provides page updates, navigation, and calls to the host. | [Page macro](crates/tertium-macros/src/lib.rs), [Action context](crates/tertium/src/context.rs) |
| Runtime | The session matches routes and checks access. It owns the active route, page identity, committed app values, and pending work. | [Routing](crates/tertium-session/src/routing.rs), [Page runtime](crates/tertium-session/src/page.rs) |
| Web host | The WASM bridge carries JSON text. The host owns the event queue, drawer, and browser history. The renderer owns live input, focus, and selection. | [WASM bridge](hosts/web/bridge/src/lib.rs), [React host](hosts/web/src/react/host.tsx), [Web shell](hosts/web/src/react/shell.ts) |
| Web styles | One stylesheet defines shared tokens and styles for the shell and Tertium controls. The generated theme stylesheet supplies app token values. | [Shared CSS](hosts/web/src/react/tertium.css), [Theme template](crates/tertium-cli/templates/web/theme.css.j2) |

`ttm` checks for a matched Tertium release at build time. The app, bridge, and host ship together without a runtime session version. Web and Swift use the same Rust session codec and pinned A2UI 1.0 messages.

## From sources to a running page

`ttm new my-app` creates a Cargo project and a starter page. The project can live outside the Tertium checkout, but its dependencies still point there. `ttm check` discovers page pairs and rejects conflicting route patterns. One Cargo helper collects Rust page contracts by route pattern and catalog exports. `.tertium/pages.rs` contains shared declarations. Target builds add `.tertium/registry.rs`. The check does not build WASM or run Vite.

The [screen checker](crates/tertium-compiler/src/screen.rs) checks the A2UI schema, supported controls, child references, bindings, and action arguments. In a `ChildList`, a relative binding uses the item type. All apps use generated routes. Each page starts from `Model::default()`. The checker rejects `createSurface.dataModel` in app screens.

`ttm build web` runs the same checks. The generated app bundles a checked screen and a Rust factory for each route. The factory registers the page's seed, load hook, and actions. The CLI copies the host and catalog into `.tertium/`, builds WASM with `wasm-pack`, and uses Vite to write `dist/web/`.

The Web host passes the committed page's screen to the A2UI message processor. It applies Rust seed values before it mounts the view. Rust runs `load` after the first view attaches to that page instance.

## Catalog extensions and Web styles

The [renderer support manifest](crates/tertium-compiler/support/renderers.json) lists catalog IDs for each target and renderer version. Web and iOS use the complete pinned Basic Catalog. Android remains unverified. The compiler checks the wire schema, binding types, and action arguments. The generated hosts check component registration against the pinned schema. Run the [catalog tests](tests/basic-catalog/README.md) when you change a renderer or catalog version.

The compiler reads the pinned Basic Catalog directly. Rust control packages declare bindings, event payloads, and renderer entries. The helper includes `tertium_controls::catalog()` and the app’s `catalogs()` exports. The build generates custom A2UI catalogs and target registration. The [schema walker](crates/tertium-compiler/src/walker.rs) checks properties without branches for individual controls.

The compiler resolves schemas locally. An app's Web module exports one React implementation as its default export. The generated app checks that the registry contains the required Web support entries. It does not edit or replace the upstream Basic Catalog. `Row` stays horizontal and `Column` stays vertical.

The optional `theme` object in `tertium.json` supplies appearance, brand colors, text scale, and density. The [theme reader](crates/tertium-compiler/src/theme.rs) checks the token values before generation. The generated app imports a stylesheet with those values. The [shared stylesheet](hosts/web/src/react/tertium.css) defines shell and control styles. The host sets mode and density attributes on the app container. The browser applies the system palette with a media query, without changing the page or session.

## Routes, history, and access

The compiler discovers routes from page file paths. It removes URL-neutral groups and treats `index` as the directory route. The generated route table uses Rust to match paths and format URLs. The matcher gives literal segments priority and decodes each path segment once. The generator emits destination structs with named, typed parameters. An action can call `ctx.navigate` without building a URL or matching on all routes.

On startup, an explicit link takes priority over a saved destination and `/`. A direct Web visit to a non-root path supplies an explicit link. An app can set `startup: true` in `tertium.json`. Its `startup` callback can read a saved path through the existing storage API. Tertium does not save routes, sign-in state, or drafts. The Web server needs an `index.html` fallback for client routes, not for assets or APIs.

The host sends navigation through the same session queue as page actions. Rust checks access before it creates the destination page. Back and Forward go through the same access check. Rust invalidates the old page and commits the new route before returning history and mount instructions together. The host applies history once, cancels old requests, and replaces the view. There is no commit acknowledgement or second Rust stack.

The app supplies a synchronous policy for protected pages. The policy can allow entry, request sign-in, or deny entry. The session holds one pending destination during sign-in. The app verifies sign-in, updates its state, and asks Tertium to resume. The session checks access again before it opens the destination. The framework does not check access before each page action or authenticate backend requests. The app and its backend still authorize business actions.

## Events, updates, and faults

The renderer resolves input into action arguments at the time of the action. It does not send each keystroke to Rust. The runtime checks the page, surface, and action source before a generated wrapper decodes the arguments. Each session owns one Rust app. Each page owns a typed model and private state. Handlers read fields with `ctx.read` and assign them inside `ctx.update`. No borrow crosses an `await`. A [waker](crates/tertium-session/src/wake.rs) schedules another turn on the owner thread without recursive dispatch.

Each accepted event returns one batch, even for a stale result. The host checks the session ID and next sequence before any effects. Rust supplies `createSurface` and the initial model on mount, then `updateDataModel` messages for changed fields. The host applies messages together and starts each request once.

A gap, duplicate batch, or bridge, history, or renderer failure stops the session. The host cancels work and offers an explicit restart without replay. It warns that restart discards unsaved edits and a prior submission might have succeeded.

Each page opening gets a new instance ID. The route and A2UI surface ID can stay the same. The runtime accepts a result only for the live session, the live page instance, and a matching pending request. Cancellation cannot reverse an operation that already completed.

## Lifecycle and local storage

The host reads `document.visibilityState` at startup and listens for `visibilitychange`. Startup sets the baseline without a callback. Rust calls the optional app lifecycle hook once per transition, then the attached page’s optional `foreground` hook on return. Foreground return keeps the current route and draft. It does not rerun `load` or repeat actions. A recreated React view attaches to the same session and renderer model. The host does not restore focus after a view remount.

A browser reload opens a new session. The framework does not restore unsaved drafts or replay actions. The [approval sample](samples/approval-list/README.md) can save the list as its start page. The list can also save one filter and read it on page load.

Rust controllers use `System::storage()` for typed `get`, `set`, and `remove` calls. The Web adapter uses namespaced `localStorage` on the current origin. The Rust calls are async, but browser storage access blocks the main thread. An absent key is not an error. Storage does not guarantee that data persists, and it is not a secret store.

## Rendering and preview

The [validation form](samples/validation-form) updates `/status` without changing `/reference`. The [approval list](samples/approval-list) uses a timer fixture and a `ChildList` to show loading, populated, empty, and retry states. A refresh copies the filter from the action. Its result updates `/rows` and `/status`, not the current filter, focus, or selection.

The [Tertium control package](crates/tertium-controls/src/lib.rs) adds `VisibilityContainer` and `DataGrid`. The [visibility control](hosts/web/src/react/visibility.tsx) hides its child without changing the surface or clearing data. The hidden child takes no space and leaves the accessibility tree. If the child holds focus, the control moves focus to the page container.

The [grid](hosts/web/src/react/data-grid.tsx) binds one model with ordered fields, summary flags, and stable row IDs. At wide widths it uses an HTML table with a caption, column headers, and row headers. At narrow widths it uses a list of summary cards. Both use the same row actions and send the same `row_id` to Rust. When the layout changes, the control restores focus by row ID and action name. If the focused row disappears, the grid takes focus.

The [portfolio catalog](samples/portfolio/src/controls.rs) supplies `PerformancePlot` only to the sample. Its [Web control](samples/portfolio/controls/performance-plot.tsx) draws a read-only line in SVG. Its [SwiftUI control](samples/portfolio/controls/PerformancePlot.swift) uses Swift Charts. The portfolio page supplies the accessible data list and summary with Basic Catalog controls. Rust selects one range and updates the SVG series, the list, and the summary in one batch.

The portfolio sample keeps messages, formatting, and the active locale in Rust. The language action updates bound labels, formatted values, and the current error without writing to draft fields. The Web host reads the optional `languageTag` from the batch and sets the page wrapper language. This changes pronunciation metadata without a second locale in the host or a new session event.

`ttm dev web` serves checked screens on port `3000`. A valid label edit reloads the browser without rebuilding WASM. An invalid edit shows a diagnostic and keeps the last valid screens. Rust edits trigger another contract check and WASM build. A change to compiled wiring, a local catalog, or `tertium.json` can require a preview restart. A preview reload does not keep the live draft. Release builds do not use preview overrides.

## Tests and limits

The [Rust session tests](crates/tertium-session/tests/) cover ordering, wake scheduling, stale results, and route entry. The [generated form test](hosts/web/tests/generated-app.mjs) covers app control registration, typed actions, conditional sections, `ChildList`, and preview. The [approval sample test](hosts/web/tests/approval-list.mjs) covers routing, access, history, storage, and lifecycle. The [portfolio test](hosts/web/tests/portfolio.mjs) covers grid reflow, row action dispatch, plot updates, themes, and a language change with live input.

Milestone 5 is a Web checkpoint. The native hosts, link declarations, and signed-device tests remain open. Manual screen-reader checks remain open. See the [renderer notes](docs/Renderer-Candidates.md) and the [Milestone 5 plan](docs/Plan.md#milestone-5-catalog-extensions-themes-and-localization). The [v1 release criteria](docs/Tertium-Design.md#release-acceptance-criteria) include lifecycle and performance checks, not a Tertium HTTP server.

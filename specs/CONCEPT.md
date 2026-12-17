# CONCEPT: Real Web. Real Native. One Rust Application.

## Manifesto

**The first way is to own the pixels.** Flutter, Slint, and other unified-renderer frameworks draw a consistent interface on every platform. That consistency is powerful, but it comes at a price: the web loses its real DOM, native controls become approximations, and the framework must reproduce accessibility, text editing, selection, and platform behavior itself.

**The second way is to embrace separate platforms behind a shared abstraction.** React Native and related approaches use native controls on mobile and translate the UI to the browser through a separate renderer. They respect platform conventions, but web semantics, styling, desktop support, and component compatibility can diverge. Developers still end up navigating multiple UI ecosystems.

**The third way is one Rust application, one declarative UI contract, and the platform's own controls.** Rust owns application behavior and data. A2UI describes the interface and its bindings. Web renderers produce real DOM, while native renderers use each operating system's UI toolkit. A compact, extensible component catalog and rigorously tested platform adapters make this possible without substituting a WebView or custom canvas for native controls.

## Architecture

```text
                    Rust application
                 (shared core + services)
                            |
             +--------------+--------------+
             |                             |
       Business logic                Canonical state
       validation, I/O              records, revisions
             |                             |
             +--------------+--------------+
                            |
                 Rust A2UI adapter
             typed components / actions
                 batched UI updates
                            |
                A2UI + custom catalog
                            |
              Platform renderer boundary
                 /                  \
         Web: real DOM           Native controls
      React / Lit / Angular     SwiftUI / Jetpack Compose
                                  (iOS / macOS / Android)
                            |
                    Future native adapters
                     WinUI 3 / GTK4

       Other A2UI-supported approach: Flutter renderer
       (mobile / desktop / web; custom-painted UI,
        not the real-DOM/native-control default)

       Rust: WASM in browser; native library on OS targets
```

**A2UI renderer landscape and target policy**

A2UI's supported renderer families include **React, Lit, and Angular** for the web; **SwiftUI** for Apple platforms; **Jetpack Compose** for Android; and **Flutter** across mobile, desktop, and web. Their maturity and supported A2UI protocol versions differ and must be verified before integration. The toolkit's primary goal is **real DOM on web and native controls on native platforms**: React, Lit, and Angular are candidate DOM renderers; SwiftUI and Compose are native-renderer candidates. Flutter is a supported A2UI renderer and a useful interoperability/reference option, but its custom-rendered UI does not satisfy the primary native-control and real-DOM requirements.

The first prototype intentionally implements **only web (React or Lit, TBD) and Android (Jetpack Compose)**. Angular, Flutter, SwiftUI/iOS/macOS, and additional desktop renderers remain in the ecosystem evaluation or roadmap rather than prototype deliverables. For macOS, evaluate **native SwiftUI on macOS first**; **Mac Catalyst** is an optional deployment path for an iPad/UIKit-based application, not a required foundation for SwiftUI macOS. Windows and Linux will require new **WinUI 3** and **GTK4** renderers, respectively.

**Responsibilities and boundaries**

- **Rust core:** data retrieval, domain models, validation, localization catalogs and formatting policy, route definitions, persistence, and authoritative application state. The same core compiles to WASM for web and native code for Android in the prototype, and targets other native operating systems as their hosts and renderers are added.
- **A2UI adapter:** converts typed Rust UI definitions and state changes into A2UI-compatible components, bindings, patches, and actions. Use stable IDs and batched updates; do not require JSON serialization in-process. Keep the protocol version explicit.
- **Renderers:** own the control tree, presentation state, focus, selection, animations, accessibility APIs, and efficient local rendering. The platform adapters produce semantic DOM (React, Lit, or Angular), SwiftUI controls, Jetpack Compose controls, or other host UI according to the renderer. The initial web renderer may be React or Lit: decide by prototype evidence. Flutter can be supported through A2UI interoperability, with its different rendering tradeoff made explicit.
- **Host-capabilities interface:** navigation, back behavior, deep links, window lifecycle, permissions, and platform integrations live outside A2UI's UI-description contract.
- **Custom catalog:** add the smallest necessary generic components (especially `Flex`, `Table`/`DataGrid`, and `Modal`) with specified cross-platform semantics. A2UI's standard catalog remains unmodified.

The app and renderer should exchange **coarse-grained actions and state changes**, not individual DOM operations. Web input, focus, scrolling, and grid virtualization should remain local to the renderer. Rust owns canonical records and mutations; versioned messages reconcile them with local edits. We should benchmark the WASM/JS boundary rather than presume it is cheap or expensive.

## Minimal prototype: market-data editor

**Goal:** prove one Rust application can drive a useful, accessible, localized, responsive UI as *real DOM on web* and *native controls on Android*, with no duplicated business logic.

### Dataset and behavior

- Load deterministic mock JSON (or generate equivalent hard-coded fixtures) containing **100 days × 1,000 stocks = 100,000 records**.
- Each record contains exactly **eight data columns**: `date`, `symbol`, `company`, `open`, `high`, `low`, `close`, `volume` (OHLCV). Use stable record IDs, e.g. `(date, symbol)`. An **Edit** action is an additional UI column, not a ninth data field.
- Display a sortable, virtualized data grid. Initially show a small visible window of rows; do not create 100,000 DOM elements or Android views.
- Provide at least date and symbol filtering so the dataset is navigable. Sorting/filtering/page windows are computed by Rust, while scrolling and visible-row rendering stay local to the UI.
- Each row has an **Edit** button that opens a modal/dialog with editable OHLCV values. `date`, `symbol`, and `company` can be read-only for the first iteration.
- **Save** validates, commits to Rust canonical state, and patches only the affected data. **Cancel** discards edits. Include a visible validation error and an unsaved-change dismissal policy. Data remains in memory; database persistence is explicitly deferred.

### Acceptance criteria

| Area | Required proof |
| --- | --- |
| Portability | Same Rust domain logic runs in browser WASM and Android native; no separate business logic implementations. |
| Web fidelity | Accessible semantic DOM controls and a navigable table/grid, not canvas or a WebView-only app. |
| Android fidelity | Compose-native controls, including a native modal and keyboard integration; no embedded web page. |
| Performance | Smooth virtualized scroll; batched updates; benchmark load time, interaction latency, memory, and WASM/JS message size. Record measurements rather than assert arbitrary speed targets. |
| Localization | English and one additional language (e.g., Spanish), localized labels, validation messages, dates, and numbers. Locale changes update the UI. Test narrow layouts and text expansion. |
| Validation | Finite nonnegative prices, nonnegative integer volume, `low <= open/close <= high`, and clear field-specific errors; Rust is authoritative. |
| Accessibility | Labeled controls and headers, keyboard/screen-reader navigation, appropriate table or grid semantics, focus transfer into/out of the modal, error announcements, and visible focus indicators. Test browser accessibility and Android TalkBack. |
| State integrity | Editing preserves grid scroll/selection; stale updates cannot silently overwrite an in-progress edit. |

### Prototype UI and data flow

```text
Mock data -> Rust records -> sort/filter/page -> A2UI binding -> Grid renderer
                                                            |
                                                      Edit row action
                                                            |
                                                        Edit modal
                                                            |
                                    local form state -> Save action
                                                            |
                                               Rust validation + commit
                                                            |
                                                data patch / error patch
```

On narrow Android screens, begin with a horizontally scrollable grid **or** a row-card presentation backed by the same data contract; choose through usability and accessibility testing. Do not silently assume a desktop-width table is useful on a phone. Treat `DataGrid` as a custom catalog component and specify its renderer behavior explicitly, including keyboard traversal, column headers, row identity, and virtualization.

## Next research and design steps

### 1. Tauri as host: reuse before forking

Determine what Tauri 2 provides for Rust application lifecycle, packaging, commands/channels, permissions, mobile plugins, deep links, and navigation-related OS events. Prototype those capabilities in a small app.

**Key question:** Can its host/plugin architecture support a *native Compose surface* on Android in place of the WebView UI, or does it require changes to Tauri's core window/activity model? A normal Tauri plugin does **not** automatically replace its WebView frontend. Compare: (a) unmodified Tauri for hosting/web integration, (b) a separate Android host using the Rust core and A2UI renderer, and only then (c) a carefully scoped Tauri fork. Avoid making the framework depend on a fork unless it delivers clear leverage.

Prototype a two-screen flow with `push`, `replace`, `back`, and a deep link to a specific stock/date. Rust owns logical routes; web maps them to History API URLs and Android to native navigation/back-stack behavior. Verify system Back, process restoration, and modal dismissal.

### 2. The 80/20 general-purpose component catalog

Build only the controls needed by most form-, content-, and data-centric applications:

| Priority | Element | Minimum portable contract |
| --- | --- | --- |
| P0 | `Flex` | Row/column, gap, padding, align, justify, grow/shrink, wrap, width constraints; CSS-standard semantics. |
| P0 | `Text`, `Icon`, `Image` | Typography, truncation/wrapping, image sizing, labels and alternatives. |
| P0 | `Button`, `IconButton` | Action, disabled/loading states, accessible labels and focus. |
| P0 | `TextField`, `Checkbox`, `Switch`, `Select` | Controlled/local input, binding, errors, keyboard/focus behavior. |
| P0 | `Scroll`, `List` | Scrolling, stable identities, simple repeated content. |
| P0 | `Modal` / `Dialog` | Presentation, dismissal, focus management, accessible announcement. |
| P0 | `Table` / `DataGrid` | Columns, sorting, virtual rows, selection and accessible row/cell semantics. |
| P1 | `Card`, `Divider`, `Spacer` | Common presentation and spacing. |
| P1 | `Tabs`, `NavigationHost` | Basic screen navigation; host owns actual routing. |
| P1 | `Menu`, `Tooltip`, `Toast` | Common overlays and feedback. |

Favor a **small typed set of layout/appearance properties** and host-provided Material-style tokens over general CSS. Define exactly which aspects are portable and which deliberately follow native conventions. Implement `Flex` on web with CSS Flexbox; evaluate Compose native layout primitives versus a shared Taffy engine for Android parity. Don't claim equivalence without tests, especially for wrapping and intrinsic measurement.

### 3. Validate A2UI as the foundation

- Compare the **actual protocol versions and component coverage** of all supported A2UI renderer families—React, Lit, Angular, Flutter, SwiftUI, and Jetpack Compose—before selecting dependencies. Define a compatibility matrix and extension/versioning policy; web and Android remain the prototype execution targets.
- Verify custom catalog support for `Flex`, `DataGrid`, and modal-edit interactions. Prefer typed in-memory bindings; retain standards-compatible JSON for interchange.
- Test renderer patch granularity, stable IDs, validation messages, local editing state, and event ownership.
- Decide whether React or Lit provides the better small, accessible, high-performance web renderer. Test rather than assume.
- Build conformance fixtures shared by the prototype web and Android renderers, then extend the same suite to SwiftUI, Angular, Flutter, WinUI 3, and GTK4 as those adapters are investigated or implemented.

## Long-tail roadmap

Once the market-data prototype is credible, pursue these capabilities in roughly this order:

1. **Application shell:** nested routing, deep links, tabs/stacks, restoration, startup and background lifecycle.
2. **State and data:** persistent SQLite storage, synchronization, offline operation, caching, optimistic mutations, conflict resolution.
3. **UI completeness:** responsive containers, richer forms, validation, pickers, charts, images, menus, overlays, drag-and-drop, advanced grid editing.
4. **Accessibility and localization depth:** RTL, full keyboard support, dynamic type, reduced motion, high contrast, screen-reader conformance, complex pluralization and input methods.
5. **Performance:** worker-based WASM execution, fast startup, binary size optimization, virtualized datasets, patch batching, large-data transport benchmarks.
6. **Additional native platforms:** iOS via SwiftUI; macOS via native SwiftUI, with AppKit integration where needed and Mac Catalyst evaluated as an alternative for UIKit/iPad-derived hosts; **Windows via a new WinUI 3 renderer**; and **Linux via a new GTK4 renderer**. Each requires real controls, host integration, and conformance tests.
7. **Host integrations:** filesystem, secure storage, notifications, camera, sharing, menus, multi-window, background jobs, permissions.
8. **Design system:** polished Material-style theme and components, typography/color/motion tokens, dark mode, optional alternative themes.
9. **Developer experience:** inspection tools, hot reload, examples, component gallery, accessibility diagnostics, profiling, CI device tests, packaging and releases.
10. **Renderer ecosystem and interoperability:** maintain compatibility with A2UI’s **React, Lit, Angular, Flutter, SwiftUI, and Jetpack Compose** renderer families as applicable; accept external agent-generated A2UI surfaces using the same component catalog, with explicit capability and security boundaries. Flutter support is optional interoperability, not a substitute for native-control backends.

## Conclusion

The foundation is **one Rust application model**, **a portable and extensible A2UI contract**, and **renderers that take their platforms seriously**. The first test is deliberately concrete: a 100,000-row market-data editor that behaves well in a real browser and on Android, with localization, validation, accessibility, and responsive presentation intact.

If that test succeeds, the framework has demonstrated its essential promise: **one source of application behavior, real web on the web, real native on native—and enough carefully chosen UI primitives to build serious software.**



## References

### A2UI Protocol and Renderers

- [A2UI — Official Repository](https://github.com/a2ui-project/a2ui) — Source code, examples, specifications, and renderer implementations.
- [A2UI 1.0 Protocol Specification](https://github.com/a2ui-project/a2ui/blob/main/specification/v1_0/docs/a2ui_protocol.md) — Component trees, data binding, actions, incremental updates, accessibility, and protocol semantics.
- [A2UI Basic Component Catalog](https://a2ui.org/reference/components/) — Standard components, properties, layout primitives, and validation.
- [Defining Custom Component Catalogs](https://a2ui.org/guides/defining-a-catalog/) — Extending A2UI with custom components such as Flex and DataGrid.
- [A2UI Renderer Reference](https://a2ui.org/reference/renderers/) — Official renderer implementations and protocol-version compatibility for React, Lit, Angular, Flutter, SwiftUI, and Jetpack Compose.
- [A2UI Renderer Development](https://github.com/a2ui-project/a2ui/blob/main/docs/public/guides/renderer-development.md) — Implementing platform-specific renderers and shared renderer behavior.
- [A2UI Universal Web Components](https://a2ui.org/guides/authoring-universal-components/) — Sharing custom Lit-based components across React, Lit, and Angular renderers.
- [A2UI Ecosystem Renderers](https://a2ui.org/ecosystem/renderers/) — Community renderer implementations and extensions.

### Rust Application Host and Platform Integration

- [Tauri 2 — Architecture and Overview](https://v2.tauri.app/start/) — Cross-platform Rust application hosting, packaging, and WebView architecture.
- [Tauri Plugin Development](https://v2.tauri.app/develop/plugins/) — Creating platform-independent Rust plugins with OS-specific implementations.
- [Tauri Mobile Plugin Development](https://v2.tauri.app/develop/plugins/develop-mobile/) — Android/Kotlin and iOS/Swift native integration.
- [Tauri Deep Linking](https://v2.tauri.app/plugin/deep-linking/) — URL schemes, app links, and platform integration for navigation.
- [Tauri Plugin Ecosystem](https://v2.tauri.app/plugin/) — Existing capabilities for storage, system integration, permissions, and device APIs.

### Native UI Platforms

- [Jetpack Compose — Layouts and Containers](https://developer.android.com/develop/ui/compose/layouts/containers) — Android's native declarative layout system.
- [Jetpack Compose — Lazy Lists and Grids](https://developer.android.com/develop/ui/compose/lists) — Efficient rendering of large datasets.
- [Jetpack Compose — Accessibility](https://developer.android.com/develop/ui/compose/accessibility) — Semantics, screen readers, and accessible interaction.
- [SwiftUI Documentation](https://developer.apple.com/documentation/swiftui) — Native declarative UI for iOS and macOS.
- [Mac Catalyst Documentation](https://developer.apple.com/documentation/UIKit/mac-catalyst) — Bringing iPad applications to macOS.
- [WinUI 3 Documentation](https://learn.microsoft.com/en-us/windows/apps/winui) — Native Windows desktop controls and application architecture.
- [GTK4 Documentation](https://docs.gtk.org/gtk4/) — Native Linux UI toolkit and widget API.

### Layout, Tables, and Data Grids

- [CSS Flexible Box Layout — MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/CSS_flexible_box_layout) — Reference semantics for the proposed cross-platform Flex component.
- [Taffy Layout Engine](https://github.com/DioxusLabs/taffy) — Rust implementation of Flexbox and other layout algorithms; potential shared native layout engine.
- [TanStack Table](https://tanstack.com/table/latest/docs/overview) — Headless table and data-grid functionality for the web renderer.
- [TanStack Virtual](https://tanstack.com/virtual/latest/docs/introduction) — Virtualized rendering of large tables and lists.
- [WAI-ARIA Authoring Practices](https://www.w3.org/WAI/ARIA/apg/) — Accessibility patterns for data grids, dialogs, menus, navigation, and other interactive controls.

### WebAssembly and Performance

- [Rust and WebAssembly Book](https://rustwasm.github.io/docs/book/) — Building browser applications with Rust/WASM.
- [wasm-bindgen](https://rustwasm.github.io/docs/wasm-bindgen/) — Rust/JavaScript interoperability and browser host bindings.
- [WebAssembly JavaScript Interface — MDN](https://developer.mozilla.org/en-US/docs/WebAssembly/Reference/JavaScript_interface) — Browser interfaces for instantiating and communicating with WASM.
- [Web Workers — MDN](https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API/Using_web_workers) — Running Rust/WASM application logic off the browser UI thread.
- [Worker postMessage — MDN](https://developer.mozilla.org/en-US/docs/Web/API/Worker/postMessage) — Message passing and structured cloning between the renderer and application worker.

### Localization, Validation, and Accessibility

- [Project Fluent](https://projectfluent.org/) — Localization system supporting complex messages, grammatical variation, and pluralization.
- [Unicode CLDR](https://cldr.unicode.org/) — Locale data and conventions for dates, numbers, currencies, and language formatting.
- [ICU4X](https://github.com/unicode-org/icu4x) — Rust-compatible internationalization libraries designed for resource-constrained and cross-platform applications.
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) — Accessibility requirements and success criteria.
- [WAI-ARIA](https://www.w3.org/TR/wai-aria-1.2/) — Semantic accessibility roles, states, and properties for web controls.

### Related Architecture and Prior Art

- [React Native Fabric Renderer](https://reactnative.dev/architecture/fabric-renderer) — Cross-platform renderer architecture using native host controls.
- [React Strict DOM](https://github.com/facebook/react-strict-dom) — Strict HTML/CSS-inspired portable component model.
- [A2UI Roadmap](https://github.com/a2ui-project/a2ui/blob/main/docs/public/roadmap.md) — Protocol and renderer development plans and maturity tracking.
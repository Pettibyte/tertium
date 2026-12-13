# Tertium v1 development plan

The [v1 design](Tertium-Design.md) defines scope and release criteria. The [user guides](user/) describe the intended developer experience. Their commands, file formats, and API names are drafts. This plan uses the [session boundary](Multi-Language.md#the-boundary-a-session-contract-not-a-shared-abi), not the proposal for multiple app languages.

The milestones are in dependency order. Work that does not depend on a blocked renderer can proceed, but it does not establish support for that target. Each milestone has an exit check. Record results by target and keep unresolved compatibility gaps in the [renderer notes](Renderer-Candidates.md). See the [iOS status log](iOS-Status.md) for iOS test results and screenshots.

## Milestone 1: Shared validation form

Build the first working slice of Tertium. The runtime and host adapters are product code. Milestone 2 adds tools around that code instead of replacing it.

The Tertium runtime is reusable Rust code. A **Tertium app session** is one instance of that runtime, from the time the host opens it until the host closes it.

### Repository layout

| Path | Responsibility |
| --- | --- |
| `crates/tertium-session/` | Reusable Tertium runtime and its app session interface for typed actions and updates. No form rules or platform dependencies. |
| `hosts/web/` | Reusable React renderer adapter and WASM bindings. Android and iOS hosts are outside this milestone. |
| `samples/validation-form/` | A real example app. Put the screen and plain Rust controller in `app/index.t.json` and `app/index.t.rs`. Keep the wire fixtures for tests. |

The [example form](../samples/validation-form/app/index.t.json) is the same file that the offline checker and Web build use. The example entry point registers the app. The reusable renderer adapter does not know the app fields or actions. Milestone 2 replaces this registration with generated wiring. The CLI, compiler, page macros, and route conventions are outside this milestone.

### Work sequence

1. Run the offline check against the [A2UI pin](../vendor/a2ui/README.md). Keep the Basic Catalog unchanged.
2. Record the AndroidX parser failure in the [renderer notes](Renderer-Candidates.md). Continue on Web only. Do not translate the protocol or add a substitute screen.
3. Add a versioned interface to open a Tertium app session, dispatch a typed action, and close it. Process actions in order. Return updates without callbacks into the host. The host adapter maps renderer events to the session interface and applies the returned updates. Keep focus, selection, and input mechanics in the host.
4. Implement the `check_reference` handler in the example controller. Reject a trimmed value shorter than three characters. Apply the [error update](../samples/validation-form/fixtures/validation-update.json) at `/status` only. For `ABC`, update `/status` to `Code accepted.` Add Rust tests for both outcomes and the patch path.
5. Connect the React DOM adapter to the Tertium app session through WASM. Test the complete action and update in Chromium and Firefox.

### Tertium app session contract

Keep the app session version separate from the A2UI wire version. Use a small interface with these operations. The names are internal, not a public SDK promise:

| Operation | Contract |
| --- | --- |
| Open | Check the session version and return the app's bundled startup surface. Open a separate session for each host instance. |
| Dispatch | Accept a named action with its source surface, source component, and resolved context. Decode the context to the app's Rust input type before calling its handler. Return model patches for the same surface. |
| Close | Release the session. Reject later dispatches without changing renderer state. |

Reject malformed input, unknown actions, and actions for a different surface without applying a patch. Keep the return type independent of the renderer and language bindings. The host adapter converts a model patch to a pinned A2UI `updateDataModel` message. Do not send keystrokes to Rust or keep a second copy of the draft there. Defer recovery snapshots and asynchronous requests to Milestone 3.

### Implementation checkpoints

| Order | Deliverable | Check before proceeding |
| --- | --- | --- |
| 1 | Renderer intake | Run the schema check. Record the AndroidX version tested and whether it accepts the exact bundled message. Before starting Android bindings, also check rendering, binding, action emission, and model updates with the candidate. |
| 2 | Rust runtime and sample | Register the example controller without putting its action name or fields in the runtime. Add workspace tests for invalid and valid input, version mismatch, invalid context, and dispatch after close. Check that the only successful dispatch patch targets `/status`. |
| 3 | Web host and runnable example | Bundle the original A2UI bytes and compile the sample Rust core to WASM. Add a repeatable build and run command for port `3000`. Test the full flow in a browser. |

### Exit check

- **Web is required.** The form uses `Column`, `Text`, `TextField`, and `Button` through the upstream DOM renderer. Submit `AB` and check that the renderer emits the [named action](../samples/validation-form/fixtures/action.json) with the current input. Rust returns the error, and the polite live region announces it. Add `C` without retyping `AB`. Submit again and check that the acceptance message appears. Neither patch resets the field, remounts it, or moves focus by itself.
- **Native follow-up.** Retry Android with an upstream renderer that accepts A2UI 1.0. See the [iOS status log](iOS-Status.md#milestone-1--renderer-intake) for the SwiftUI checks.

Record the resolved packages, toolchain versions, commands, and results per target. On Web, automate the action, patch, and input checks. Check the error announcement with a screen reader and record it separately. An accessibility tree assertion alone does not prove that the message was announced.

Demonstrate reuse by changing a label in the example screen and rebuilding without editing a host. This exit check does not waive the Android or iOS requirements for v1.

## Milestone 2: Project tools and typed compilation

Source guides: [Getting started](user/getting-started.md), [Pages](user/pages.md), [Routing](user/routing.md), and [Build and deploy](user/build-and-deploy.md).

The Web workflow is implemented. The development CLI creates, checks, builds, and previews a Web app. It reuses the Milestone 1 runtime, WASM bridge, and React adapter. The generated starter uses the validation form with generated registration.

### Scope and target gates

The generated starter runs from a separate app directory and references the local Tertium checkout. Stand-alone packaging is outside this milestone. Android remains blocked at the parser. See the [iOS status log](iOS-Status.md#milestone-2--generated-app) for the Simulator checks. The three-target exit check remains open.

### Web implementation

| Deliverable | What it does |
| --- | --- |
| Project discovery | `ttm new <name>` creates a Web starter. The compiler reads `tertium.json` and finds paired `.t.json` and `.t.rs` files under `app/`. It rejects invalid manifests and unpaired files. |
| Routes and page contracts | The CLI generates Rust modules and route metadata from file paths. Discovery handles `index`, URL-neutral groups, literal precedence, and required path parameters. It rejects equivalent route patterns. Rust declarations define page access, model types, and action inputs. |
| Compiler checks | `ttm check` validates against pinned local schemas without a platform build. It checks component references, supported controls, binding types, action arguments, `ChildList` scopes, and `VisibilityContainer` properties. |
| Generated Web project | `ttm build web` generates registration, typed dispatch, and the WASM entry point. It builds static files under `dist/web/`. The Milestone 1 example remains a separate host regression test. |
| Web preview | `ttm dev web` serves on port `3000`. Valid screen edits refresh without a WASM rebuild if registration stays the same. Invalid edits show a diagnostic and leave the last valid screen available. Rust changes trigger a new contract check and WASM build. |

### Compiler and host boundary

Use a small explicit Rust declaration for page metadata. Limit `#[tertium::page]` and the `PageModel` derive to the form and list fixtures. Do not infer contracts from method bodies. Derive the compiler contract from the same Rust declarations that the runtime uses. Generate typed calls and use Cargo to check them. Generate route metadata and constructors now. Leave route transitions to Milestone 4.

Generate the WASM entry point and Vite project path for new apps. Use the same generated registration for `check`, `build`, and `dev`. In preview, let a checked screen edit replace the startup screen, not the compiled action handlers. If an edit changes the Rust contract, require a Rust rebuild. This milestone does not promise to preserve drafts across a preview reload.

Report errors with the source file and relevant route, component, binding path, or action. Include the target for unsupported controls. Treat schema validity and renderer support as separate checks. Keep the Basic Catalog unchanged and keep renderer versions separate from the schema pin. Limit preview overrides to development builds. Release builds bundle checked screens and do not load new screen definitions at runtime.

### Conditional sections

The feasibility check passed in Chromium and Firefox. `VisibilityContainer` uses a `visible` Boolean binding and a `child` component reference. The [Tertium catalog](../catalogs/tertium/v1/catalog.json) defines this contract. A screen selects it with `@catalogId` alongside the unchanged Basic Catalog.

The [React implementation](../hosts/web/src/react/visibility.tsx) registers the control with the A2UI React renderer. It uses React hooks and is not an implementation for Lit or Angular. Those renderers can share the catalog definition but need a compatible control implementation.

The browser tests changed `visible` with `updateDataModel` on the existing surface. The hidden field took no space and left the accessibility tree. The app container received focus when the hidden field held it. The field showed its previous draft when it returned. Manual screen-reader testing remains open.

### Verification and follow-up

- **Web build passed.** The generated app ran from outside the checkout in Chromium and Firefox without host edits. The browser tests covered generated form dispatch, a bound `ChildList`, and validation for the selected mode.
- **Compiler checks passed.** Rust tests cover missing sources and access declarations, duplicate routes, invalid bindings and action payloads, unsupported controls, and invalid visibility bindings or child references.
- **Web preview passed.** A label edit refreshed preview without a WASM rebuild. An invalid binding kept the last valid screen and showed the source error. The preview recovered after the next valid edit.
- **Native follow-up remains open.** Build the same starter on Android and iOS after their host gates clear. Run the form, conditional section, and list checks without app-specific host edits.

Runtime navigation, protected-route handling, asynchronous page loads, general custom-control support, and the HTTP server stay in later milestones. `VisibilityContainer` is the only custom control in this milestone. Do not add a screen macro or fragment syntax.

## Milestone 3: Page state, asynchronous work, and storage

Source guides: [Pages](user/pages.md), [App lifecycle](user/app-lifecycle.md), and [System API](user/system-api.md).

### Scope and target gates

The first checkpoint is Web in Chromium and Firefox. One generated app opens a public index page. The user guides are drafts, not API commitments. Routing, sign-in, durable effect replay, and offline sync are outside this milestone.

Native verification stays open. AndroidX rejected the pinned A2UI 1.0 wire protocol. See the [iOS status log](iOS-Status.md) for the SwiftUI checks. The Web checkpoint does not change the [v1 release criteria](Tertium-Design.md#release-acceptance-criteria).

### 1. Session contract and recovery

**Code and dependencies.** Extend `crates/tertium-session/src/lib.rs`, then `hosts/web/bridge/src/lib.rs` and `hosts/web/src/react/host.tsx`. Start from the Milestone 2 typed dispatch and keep the renderer independent of WASM bindings. Keep the session version separate from A2UI 1.0. Reject version mismatches before opening the surface. Storage is the only host capability in this checkpoint. It does not need a negotiation framework.

One queue per session orders actions, lifecycle events, and request results. The runtime returns batches without synchronous callbacks into the host. A batch contains a session ID, a sequence number, page-scoped patches, and typed requests. Request IDs correlate results with pending requests. The wire format specifies tags, missing versus null fields, and lossless ID and sequence encodings. The checkpoint uses fixed queue limits and one timeout policy with typed errors.

The host applies each contiguous batch as one UI transaction. It then hands all requests to the adapter before it advances the sequence watermark. Handoff does not wait for results or dispatch them back into Rust. An adapter start error becomes a queued result. The host ignores batches at or below the watermark. If the host cannot finish a handoff, it closes the session instead of retrying that batch.

On a gap, the host pauses dispatch and takes a state-only snapshot with the current page ID, app-owned model values, and sequence. It applies those values in place, without overwriting live drafts or remounting surviving controls. The runtime interrupts pending requests with a batch sequence above the watermark and at or below the snapshot sequence. The host did not hand off those requests. Requests already handed off can finish. The host advances the watermark to the snapshot sequence and resumes dispatch without replaying requests.

A snapshot never runs `load` or repeats an action. This prevents repeat starts in the live session. It does not guarantee exactly-once external operations or retry a write with an unknown outcome.

**Tests.** Rust tests cover version rejection, batch order, snapshot state, and interrupted, duplicate, and wrong-type results. A browser test injects a gap and a duplicate through the Web adapter. It checks that a started request finishes once, a skipped request never starts, and recovery keeps the focused field and draft.

### 2. Page instances and async handlers

**Code and dependencies.** Build on step 1 in `tertium-session`, the `tertium` API, `tertium-macros`, `tertium-compiler/src/screen.rs`, and `tertium-cli/src/generate.rs`. Today the macro accepts synchronous `Updates`, and `PageModel` supplies a descriptor only. Generated Web wiring opens the index and registers handlers. Extend it to create a page instance and register its load hook. Keep existing synchronous actions and JSON-seeded forms working.

Each app session has its own ID. Each page open allocates a new instance ID, even for the same route and A2UI surface ID. For a Rust-seeded page, generate the initial model from `Default` and `Serialize`. Check that its serialized shape matches the compiler descriptor. Reject competing JSON seed data for that page. Keep generated registration and the checked preview screen compatible. Release builds still use bundled screens.

Rust runs `load` once after the page model and initial snapshot exist. The runtime starts the hook after the host attaches the initial view for that instance. Async actions and `load` use a typed page-scoped context. The context publishes explicit field updates without lending mutable model state across an `await`. The runtime accepts other events while a future waits. This checkpoint does not add a general task scheduler. The compiler keeps context and hook parameters out of the A2UI action payload.

On page or session close, the runtime invalidates its identity before it cancels tasks and asks adapters to abort pending work where possible. It accepts a result only for a live session, the intended live page, and a pending request with the matching result type. The first valid terminal result consumes the request. Late task updates get the same page identity check. Cancellation cannot undo work that an adapter or server already completed.

**Tests.** Rust tests drive a pending load, dispatch another action, and close and reopen the same startup page before the old load completes. Check fresh IDs, one load per instance, and no old patches. Add compiler tests for bad hook signatures, seed conflicts, and wrong action arguments. In the browser, use a test-only close and reopen of the startup page, not a router.

### 3. Shared approval list

**Code and dependencies.** After step 2, add one shared A2UI screen and Rust controller as a generated-build sample. Reuse the compiler's `ChildList` checks and the generated-app browser harness in `hosts/web/tests/generated-app.mjs`. Keep the Basic Catalog unchanged.

An app-owned test service controls when the list completes and what it returns. The same sample exercises async Rust handlers, WASM, and React without a network dependency. Step 5 exercises the host-request path with storage. A reusable HTTP capability is outside this checkpoint and does not block routing or the optional HTTP server.

The list shows loading, populated, empty, and retry states. Allow one list request per page at a time, but keep the filter editable. Each request uses the filter captured at its start. Its completion patches only `/rows` and `/status`. The host keeps input, focus, and selection outside that update.

**Tests.** Rust tests check all four transitions, retry, one in-flight request, and patch paths. Browser tests hold a refresh, change the filter, and select part of the new text. Release the response and check the rows, field value, focus, and selection range. Check that the next refresh uses the new filter. Check the visible retry message and record a screen-reader check of its announcement separately.

### 4. Foreground return and view recreation

**Code and dependencies.** Build on steps 1 and 2 in `host.tsx` and the bootstrap in `tertium-cli/src/generate.rs`. Split view detach from session close and WASM `free()`. Keep the session and renderer model alive outside the React view. Use initial `document.visibilityState` and deduplicated `visibilitychange` transitions. Keep lifecycle events internal for this first checkpoint.

**Required follow-up before Milestone 3 closes:** Expose foreground and background transitions to app code. Test one callback per actual transition and two independent sessions. Test a refresh on return without a second `load`, a repeated submission, or loss of a live draft. Test view recreation separately from process restart. Do not depend on a final callback. See [proposal 4.5](M1-M5-improvements.md#45-application-lifecycle).

Foreground return keeps the current page and draft. It does not rerun `load`, repeat an action, or cancel all pending requests. A recreated view attaches to the same page and renderer model. There is no separate draft store or focus restoration after remount.

A browser reload or discarded-tab restart opens a new session and page. The framework does not restore drafts, replay actions, or promise a final save callback.

**Tests.** Rust tests check ordered lifecycle events and no automatic loads or requests on return. Browser tests exercise visibility transitions and view detach and reattach. Check the page identity, draft, and load and action counts. Reload and check for a new session and page without the unsaved draft.

### 5. Typed key-value storage

**Code and dependencies.** Use step 1 for typed host requests and step 2 for async controller calls. Add the Rust API in `tertium` and the Web adapter under `hosts/web/src/`. Include the adapter in generated builds. Offer async `get::<T>`, `set`, and `remove` with Serde JSON values. A missing key returns `Ok(None)`. Removing an absent key succeeds. Distinguish invalid keys, encode and decode errors, quota limits, and unavailable storage. A corrupt value is not missing data. A failed write leaves the current draft usable and does not report success.

Use namespaced `localStorage` for small values. The generated host supplies a stable app namespace across reloads. Namespace migration is outside this checkpoint. This backend needs no database setup, but browser calls block the UI thread even though Rust awaits the result. Keep stored values small. Map browser quota and blocked-store errors to the typed API without a silent memory fallback. The browser can clear storage, and the API is not a secret store.

The list example explicitly saves one filter preference and shows it after reload. The app reads this value from storage. The framework does not restore the unsaved draft. After deletion, the next reload shows the default preference.

**Tests.** Rust tests use a fake host for typed round trips, missing values, validation, codec errors, and typed failures. Browser tests check real writes, reads, and deletes across reload on the same origin. Inject quota and unavailable-store failures at the Web adapter and check that both reach Rust without changing the current draft.

### Exit checks

**Web checkpoint.** Run the Rust and compiler tests and the generated app in Chromium and Firefox. Record the results for recovery without repeat effects, stale-result rejection, async list states, input preservation, lifecycle, and storage. Keep the generated form and preview tests as regressions.

**Native verification remains open.** After the renderer gates clear, run the same shared example on Android and iOS without app-specific host edits. Check list rendering, lifecycle and view recreation, late results, and storage read, write, delete, restart, and failure. Record the evidence by target.

## Milestone 4: App shell, access checks, and links

Source guides: [Routing](user/routing.md), [Navigation](user/navigation.md), [Sign in and protect a page](user/auth.md), [App lifecycle](user/app-lifecycle.md), and [Build and deploy](user/build-and-deploy.md). Treat their API examples as drafts.

### Scope and target gates

The first checkpoint is Web in Chromium and Firefox. Extend `samples/approval-list/` with a public home, the approvals list, a protected detail route, and a public sign-in page. Use an app-owned test verifier and records. No identity provider, HTTP server, or full approval workflow is necessary for this checkpoint.

Android remains blocked at the A2UI parser. See the [iOS status log](iOS-Status.md) for iOS routing and link-file evidence. Signed-device checks remain open. The [v1 release criteria](Tertium-Design.md#release-acceptance-criteria) do not change.

### 1. Extract starter and Web files

**Code and dependencies.** Start with `starter` and `web` in `crates/tertium-cli/src/generate.rs`. This step does not depend on routing. Move static files out of Rust strings. Copy them unchanged. Use MiniJinja only for text that needs substitutions or branches. Use `quote!` for generated Rust and `serde_json` for generated JSON. Do not add a shared template system.

**Rust checks.** Extend `crates/tertium-cli/tests/starter.rs`. Generate a starter outside the checkout and run `ttm check`. Check that the extracted files land at the expected paths and that substituted values survive quoting.

**Browser checks.** Run `ttm build web` and `ttm dev web` on the generated starter. Use `hosts/web/tests/generated-app.mjs` to check form submission and preview refresh before the routing changes.

### 2. Generate typed destinations and match URLs

**Code and dependencies.** Extend discovery in `tertium-compiler/src/project.rs` and route generation in `tertium-cli/src/generate.rs`. Reuse the discovered patterns and their checked parameters. Keep the existing validation for flat drawer entries in manifest order. Reject entries that name missing pages or need path parameters.

Generate one named argument struct per parameterized route. A controller can call `ctx.navigate(routes::ApprovalDetail { request_id })` without writing a URL. Generate a distinct Rust type for each path parameter, such as `ApprovalDetailRequestId`. It wraps one decoded segment. It does not prove that the record exists or grant access. The app converts raw action input at the route boundary. The same argument struct supplies the typed parameters to `load` and to the page's access hook. Routes without parameters need only a unit struct.

Each generated destination converts to a common route value. The app does not match on an exhaustive route enum or pass string route IDs. Generate names from URL patterns, not discovery order or group names. Report naming collisions at both source paths. Extend `tertium/src/context.rs` and the wrappers in `tertium-macros/src/lib.rs` to use the existing owned `ActionContext`. Keep route arguments out of A2UI action payload contracts. Keep existing handlers and `load` hooks valid.

Put one matcher and URL formatter in Rust, backed by the generated route table. Match literal segments before parameters. Split the path before decoding and decode each segment once. Reject malformed escapes and invalid UTF-8. Round-trip supported values as single path segments. Use path parameters only. Queries and fragments do not supply route arguments.

**Rust checks.** Extend `tertium-compiler/tests/discovery.rs` and the authoring and CLI tests. Cover groups, `index`, literal precedence, unknown paths, missing segments, and malformed escapes. Round-trip encoded values without creating extra segments. Compile a destination with named fields. Reject a missing field and a parameter of the wrong type. Add an unrelated route and check that the original caller still compiles. No browser is necessary for these checks.

### 3. Open pages through the session and keep history in the host

**Code and dependencies.** Use step 2 in `generate.rs`, `tertium-session/src/lib.rs` and `src/page.rs`, `hosts/web/bridge/src/lib.rs`, and `hosts/web/src/react/host.tsx`. Generate one checked page factory per route instead of wiring only `/`. Bundle the screens, seeds, actions, and load hooks. Keep `ttm check` independent of the Web build.

Extend the versioned session contract for route requests and commit reports. Use the existing ordered queue. Rust resolves the requested destination before the host commits it. The Web shell uses browser history for push, replace, and Back or Forward. Rust holds the active route and page instance, not a second stack. The host reports each accepted commit once. The session rejects a commit for a superseded request. A commit report does not start another route request. On Back or Forward, check the candidate before mounting its surface. Use a shell not-found state for unknown local URLs. Do not silently open `/`.

Reuse page invalidation from Milestone 3. Close the old page before canceling its requests. Open a fresh instance for each committed page and run `load` after attachment. Keep the shell mounted across page changes. Do not preserve drafts across route changes. Keep same-page recovery and view recreation unchanged. If a sequence gap interrupts a route commit, close the session rather than replay a history change.

**Rust checks.** Extend `tertium-session/tests/page_session.rs`. Check route parameters at `load`, fresh page IDs, one load after attachment, and rejection of late actions, navigation requests, and results from the old page. Check that recovery does not reissue navigation.

**Browser checks.** Open a detail page from an A2UI action. Check the URL and displayed ID. Navigate with the drawer, Back, and Forward. Check replacement without an extra history entry. Open the drawer with a keyboard, dismiss it, and check focus return. After a route change, check that focus goes to the new page and cannot reach the old page.

### 4. Guard route entry and resume after sign-in

**Code and dependencies.** Use steps 2 and 3 in `tertium/src/lib.rs`, `tertium/src/context.rs`, `tertium-macros/src/lib.rs`, and `tertium-cli/src/generate.rs`. Enforce access in the session before page creation. Keep `PageAccess::Public` and `PageAccess::Authenticated`. Add a synchronous Rust hook for authenticated routes. The hook gets typed destination arguments and reads app-owned session state. It returns `Allow`, `SignInRequired`, or `Forbidden`. Require one public sign-in page and a hook when an app declares protected routes. Reject duplicate sign-in markers.

Check access on every route entry, including history traversal. Do not check again before each A2UI action. The app owns session freshness and its business authorization. Its backend still authorizes record access and changes. Tertium does not supply a `CurrentUser` type or store credentials. The sign-in handler can await the app verifier, update app state, and call `resume_after_sign_in` with a typed fallback.

Keep one pending destination in memory. For `SignInRequired` on a push, push sign-in instead of the blocked URL. If the browser already shows the blocked URL on startup or traversal, replace that entry with sign-in. A newer request that needs sign-in replaces the pending destination. Leaving sign-in without resuming discards it. On resume, consume and check the pending destination. If none is pending, check the fallback. Replace the sign-in history entry on success. For `Forbidden`, show an access-denied state without opening the protected page. If resume returns `SignInRequired` again, keep the intended destination and stay on sign-in without adding history.

**Rust checks.** Check invalid sign-in declarations at compile time. Test all three access decisions, pending destination replacement and cancellation, fallback, and a second policy call on resume. Use counters to prove that a denied page never creates its model or runs `load`. Check that an obsolete sign-in page cannot resume navigation.

**Browser checks.** Visit a protected detail URL while signed out. Submit a failed sign-in, then a successful sign-in. Check that the intended record opens only when the hook allows it. In a separate run, return `Forbidden` after successful verification. Check the denial state and the absence of protected content. Use Back and Forward to check that sign-in does not form a redirect loop.

### 5. Resolve startup, app-saved routes, and Web links

**Code and dependencies.** Use the matcher, session entry path, and access checks from steps 2–4. Extend the generated bootstrap and preview in `tertium-cli/src/generate.rs` and `src/main.rs`. Extend the Web adapter and reuse the storage request path in `tertium/src/context.rs` and `hosts/web/src/requests.ts`.

Resolve startup in this order: explicit incoming URL, one optional app-supplied saved destination, then `/`. On Web, a direct visit to a non-root path is explicit. Treat a fresh visit to `/` as the landing page unless the host has explicit route intent. An explicit unknown URL shows not found and does not fall through to a saved route. Treat an invalid saved destination as absent. Do not fall through after access denies a valid destination.

Let the app opt in to a startup callback that returns one typed destination or none. Provide only the existing storage API for that callback. Use the existing request queue before the first page attaches. Do not mount a temporary page to read storage. The app chooses what to save and handles read failures. Use the route formatter and matcher to save and read a path, not a generated route index. The framework does not store routes, drafts, or pending actions. Foreground return alone does not reopen a page.

Use the same route entry path for links delivered to an open host. On Web, a normal direct visit starts a session. Links handled inside the current app and browser history traversal use the current session. The static host serves `index.html` on direct route visits. It excludes assets and APIs from that fallback.

Keep preview overrides keyed by route. A checked screen-only edit refreshes preview without a WASM rebuild if its wiring stays the same. Invalid edits leave the last checked screens available. Changes to the route table or compiled wiring require a rebuild or an explicit preview restart. Release builds use bundled screens only.

**Rust checks.** Test link precedence over a saved route, saved route precedence over `/`, and invalid saved data. Check that an unknown explicit URL does not read storage or open the default. Check that a valid saved protected route uses the same access hook as a direct link.

**Browser checks.** Serve the production bundle with route fallback. Paste the detail URL into a fresh tab and reload it. Save a different route through the sample, then check launch at `/` and launch at the detail URL. Check that a same-session link does not restart the app. Use the generated preview to edit a detail label, then introduce and fix a bad binding. Check that valid text changes do not rebuild WASM.

### 6. Generate mobile link files and check platform handoff

**Code and dependencies.** This step follows steps 2–5 and the native renderer and host gates. Extend the project manifest in `tertium-compiler/src/project.rs` and the native project generation that will follow `tertium-cli/src/generate.rs`. Reuse `links.origin`, `android.applicationId`, and `ios.bundleId`. Accept the Android signing certificate fingerprint and Apple application identifier from the app team. Do not put signing secrets in the manifest.

Generate the Android intent filter and `assetlinks.json`. Generate the Apple Associated Domains entitlement and `apple-app-site-association`. The app team publishes both files under `/.well-known/` on its HTTPS origin. Feed cold and warm Android intents and iOS Universal Links into the same route entry path. Each native host owns its own stack and Back behavior. Keep the shared screens unchanged.

**Rust checks.** Use fixture app IDs, origin, and signing identifiers to check generated declarations and association files. Check that missing inputs produce a source diagnostic for the selected target. These tests do not prove OS association.

**Device checks.** Use signed Android and iOS installs with published association files. Open the same record URL on cold and warm launches. Check saved-route precedence, sign-in and denial, unknown in-app routes, Back, and destination replacement. Remove the app and check that the URL opens the record route in the browser. A browser test alone cannot prove mobile handoff.

### Exit checks and simplicity review

**Web checkpoint.** Run the Rust workspace tests and the generated flow in Chromium and Firefox. Record the results for typed navigation, access, startup precedence, direct links, history, and preview. Keep the Milestone 3 lifecycle, storage, and recovery tests as regressions. Record a manual screen-reader check for the drawer and route changes separately from DOM assertions.

**Native follow-up remains open.** Record generation and signed-device results by target when the renderer gates clear. Do not count the Web checkpoint as native support.

**For human review.** The named route structs meet the authoring requirements without exposing a public route enum. Per-parameter Rust types add generated code. Keep them as thin segment types, not a custom parser or a domain ID framework. Saved-route startup adds a pre-page storage path. Keep it to one optional read phase, not a startup scheduler. Keep MiniJinja local to files with substitutions. Do not add a second history stack, an async access engine, or a framework identity store.

## Milestone 5: Catalog extensions, themes, and localization

Source guides: [Layout](user/layout.md), [Custom controls](user/custom-controls.md), [Themes](user/themes.md), and [Pages](user/pages.md). The guides are drafts. This plan uses explicit control mappings and inline theme configuration in `tertium.json`.

### Scope and target gates

The first checkpoint is Web in Chromium and Firefox. Use a small holdings and performance sample with fixture data and a detail route. Add a form with a language switch to prove that translated validation preserves input. The complete banking and approval workflows stay in Milestone 6.

Android remains blocked at the A2UI parser. See the [iOS status log](iOS-Status.md) for the SwiftUI controls and theme checks. The Web checkpoint does not replace the all-target exit check. Keep the Basic Catalog unchanged. `Row` stays horizontal and `Column` stays vertical. Do not add `FlexBox` or other renderer families.

### 1. Check catalog support and generate registration

**Code and dependencies.** Start from the Milestone 4 `check`, `build`, and `dev` paths in `crates/tertium-cli/src/main.rs` and `generate.rs`. Extend `crates/tertium-compiler/src/project.rs`, `schema.rs`, and `screen.rs`. Extend `crates/tertium-cli/templates/web/app.ts.j2` and `hosts/web/src/react/host.tsx`. Use `visibility.tsx` as the first catalog implementation to register through the new path.

List app control packages in `tertium.json`. Each entry points to one local A2UI catalog and maps component names to implementation entry points for each selected renderer. Resolve catalog references locally and use the existing `catalogId` and `@catalogId` rules. Use one explicit mapping per component and renderer, not discovery by filename. Generate imports and registration against the pinned renderer. Leave the upstream Basic Catalog registration intact.

Replace the hard-coded support list in `screen.rs` with a manifest for each pinned renderer version. Key support by catalog ID and component name. A registered upstream control is not necessarily in the checked subset. Publish that subset by target and mark unverified targets as such. Report the screen, component, and target for missing or unsupported implementations.

Keep schema checks, support checks, and Rust type checks separate. For app controls, reuse the page descriptor format to declare the expected types of bound properties in the manifest. Reuse the existing named action contract for actions. Do not infer Rust binding types from arbitrary JSON Schema. Use one checked action-source list for both validation and generated dispatch. A catalog or implementation edit can require a preview restart. Screen-only changes retain the existing preview rules.

**Rust checks.** Extend `crates/tertium-compiler/tests/discovery.rs`, `screens.rs`, and `crates/tertium-cli/tests/starter.rs`. Check local package resolution, duplicate registrations, and catalog IDs that use the same component name. Reject missing implementations, unknown registrations, wrong binding types, and wrong action arguments. Check generated imports for an app outside the checkout without building WASM.

**Browser checks.** Extend the generated build harness in `hosts/web/tests/generated-app.mjs`. Compare the supported manifest entries with the actual catalog registrations from the pinned renderer. Build an external app with one small app-owned control and no generated project edits. Prove that the control resolves a binding, dispatches to the intended Rust action, and shows the returned patch. Keep the `VisibilityContainer` tests as regressions.

### 2. Add the built-in `DataGrid`

**Code and dependencies.** Use step 1 to extend `catalogs/tertium/v1/catalog.json` and add a React implementation beside `visibility.tsx`. Extend `screen.rs` and `generate.rs` to validate and register the grid's named actions. Reuse the Milestone 4 typed route API for the sample's open-record action.

Bind one typed grid model with ordered fields, summary flags, and rows with stable IDs and display values. Declare an ordered list of named actions and their labels once on the grid. Each row offers those actions in the same order. Give each button a name that identifies both the action and the record. Each action sends the row ID with the grid's source component ID. Rust chooses what the action does. The grid does not load records or choose routes.

Use a semantic table at wide widths and summary cards at narrow widths. Choose the layout from the space available to the control, not the device type. Preserve row order. When the layout changes, restore focus to the same row and action. If that row disappears, move focus to the grid. Do not add sorting, selection, or paging.

**Rust checks.** Reject a wrong model shape, duplicate action names, undeclared actions, and handlers with the wrong row ID type. Compile a grid with two named actions. Test both actions through `tertium-session` and reject an event from the wrong component. Test that the open action selects the typed detail route for the supplied ID.

**Browser checks.** Resize the grid container across the layout threshold with focus on a row action. Check table headers, summary fields, row order, and focus in both directions. Invoke both actions from both layouts and check that they receive the same record ID. Open the full record from a card. Remove the focused row and check the fallback.

### 3. Add a read-only performance plot

**Code and dependencies.** Use step 1 to add a Tertium catalog entry, compiler binding check, and plot implementation beside the other React controls. Extend the sample controller with the existing `PageModel` and `ActionContext::update` API. This step does not depend on the grid.

Bind a typed series to a static line plot. Use standard A2UI controls for date-range selection. Use `Text` for the summary and a `ChildList` for the accessible data view. Derive all three views from the same selected data in Rust and publish one update batch. Keep the plot out of keyboard traversal and the screen-reader reading order because the data view supplies the same information. Do not add point selection, pan, or zoom.

**Rust checks.** Reject a nonnumeric series binding. For two ranges and an empty range, test that the controller publishes matching plot points, summary, and data rows in one batch.

**Browser checks.** Change the range with the keyboard. Check that the visible plot, summary, and data rows reflect the new range. Check that the empty range leaves no stale plot and that the data view remains accessible without interacting with the plot.

### 4. Apply a shared theme to the shell and controls

**Code and dependencies.** Extend the `tertium.json` reader in `crates/tertium-compiler/src/project.rs` and the Web bootstrap in `generate.rs` and `app.ts.j2`. Map the tokens in `hosts/web/src/react/shell.ts` and `host.tsx`. This work can start from the Milestone 4 shell. Use the controls from steps 2 and 3 for integration checks.

Add one optional `theme` object with system, light, or dark mode. Accept an optional `primary` and `onPrimary` pair per appearance, a positive text scale, and comfortable or compact density. Omission keeps platform defaults. Apply both brand colors to primary actions. Apply text scale and density only where the renderer exposes hooks. Keep user text scaling, contrast, visible focus, and usable touch targets. Do not add per-control overrides or styling properties to A2UI.

**Rust checks.** Test defaults, invalid modes and density values, incomplete or malformed color pairs, and nonpositive text scale. Check that generation passes the same tokens to the Web bootstrap.

**Browser checks.** Check both brand colors on a primary action in forced light and dark modes. Change the browser's preferred appearance in system mode. Check that the colors change without losing the active form draft or focus. Test contrast, visible focus, and touch target size with compact spacing and large text.

### 5. Localize labels, messages, and values in Rust

**Code and dependencies.** Extend the sample controllers with shared Rust translation resources and a locale-aware formatter. Reuse `PageModel`, `ActionContext::update` in `crates/tertium/src/context.rs`, and the patch path in `hosts/web/src/react/host.tsx`. The form can start independently. Apply the same resources to the grid and plot data view from steps 2 and 3.

Keep the active locale in app Rust. Use a standard language picker and an explicit action. Keep validation codes separate from their display strings. On a locale change, update bound labels, the current error, and formatted values without writing to draft fields. Format dates, numbers, and currency from the same raw values for both locales. Use the same resources and formatter across targets. Do not introduce resource-file discovery, translation syntax in A2UI, or a locale event in the session contract.

**Rust checks.** Test message selection, default locale fallback, and date, number, and currency formatting for two left-to-right locales. Test that a language change translates the same current error and does not include draft fields in the patch.

**Browser checks.** Type a draft, trigger a validation error, and switch languages. Check that labels, accessible names, and the existing error change in place without replacing the field or its value. Check the formatted values in the grid and performance views. Test long labels at narrow widths and large text. Check error announcements and pronunciation with a screen reader, not just the accessibility tree. If the host needs a language tag, derive it from the app's committed locale instead of tracking a second locale.

### 6. Repeat the checks on the native hosts

**Code and dependencies.** After steps 1–5 and the native host gates, extend the Compose and SwiftUI host adapters and their platform generation. Reuse the shared catalogs, checked contracts, and sample sources. Use each pinned renderer's registration and theme hooks. Do not patch generated projects or translate the A2UI wire protocol.

**Rust checks.** Check that each native registration includes the required catalog and implementation mapping. Test missing implementations and the shared theme input without a device. These checks do not prove native rendering or accessibility.

**Device checks.** Run the shared sample on Android and iOS. Check registration, wide and narrow views, row actions, focus, date-range changes, theme modes, large text, and both locales. Use TalkBack and VoiceOver for names, reading order, error announcements, and focus return.

### Exit checks and simplicity review

**Web checkpoint.** Run the Rust workspace tests and the generated sample in Chromium and Firefox. Keep the existing generated form, approval, and preview checks as regressions. Record keyboard and accessibility tree results separately from manual screen-reader results. A browser test does not prove that a screen reader speaks an error.

**All-target exit.** Record results against each pinned renderer. All three targets must register the same required controls without generated project edits. Complete the same tasks at wide and narrow widths. Check focus, reading order, error announcements, two left-to-right locales, long labels, large text, and light and dark modes. Leave a failing target open.

**For human review.** Multiple grid actions add compiler wiring and focus tracking. Keep one action list for every row and one fixed row ID payload. The manifest adds a second description of bound properties. Limit it to the existing Rust descriptor format. Do not build a general action or schema plug-in system. Keep the plot separate from its text and data view. Use app-owned locale state and existing patches instead of a translation engine in the host.

## Milestone 6: Reference apps and portability

1. Build the approval app from shared A2UI and Rust. Open a pending request, review it, and approve or reject it with a note. Show a correctable error and a success result. Exercise links, sign-in, draft retention, and saved filters.
2. Build the banking app from shared A2UI and Rust. Show balances, transactions, holdings, and cost basis. Open the full holding from a narrow summary card. Change the chart date range with standard controls.
3. Build both apps on all three targets. Add a route, move an action, and bind a field using only shared app sources. Rebuild native apps and check the Web preview for A2UI edits.
4. If a renderer lacks a feature, try a simpler shared flow first. Keep the required task accessible. Record a release blocker if the shared subset still cannot support the task.

**Exit check:** Both apps pass their tasks on all targets without app-specific controls or host edits. Check narrow layouts, keyboard use, screen readers, large text, and two left-to-right locales in both apps.

## Milestone 7: Optional HTTP server

Source guides: [HTTP server](user/http-server.md) and [Return JSON from a route](user/json-api.md). This work can proceed after milestone 2. It does not require a renderer or a running client.

1. Discover Rust handlers in `api/` and map them under `/api` by default. Support an explicit absolute path override. Reject duplicate method and path pairs. Serialize typed JSON responses.
2. Build an opt-in native executable with no renderer or WASM dependency. Keep server handlers and their private dependencies out of all client builds. Allow the server and clients to share data types without sharing secrets or device storage.
3. Call the app's request verifier before protected handlers. Return `401 Unauthorized` without a redirect or handler call if the request has no valid session. Do not use client page state to authenticate a request.

**Exit check:** Run the server separately. Check that `/api/time` returns public JSON. Check that `/api/whoami` returns the verified user and rejects an unverified request. Check the client builds for server-only code and dependencies.

## Milestone 8: Packaging and v1 release

1. Run clean builds from a fresh checkout with pinned toolchains and resolved dependencies. Check the devcontainer build and KVM emulator lane. Use macOS with Xcode for iOS build and signing.
2. Deploy the Web bundle with WASM MIME handling and route fallback. Exclude assets and API paths from that fallback. Install signed Android and iOS builds on devices. Test live HTTPS links and app-owned sign-in against the signed builds.
3. Test the developer guides from a fresh checkout or a generated app, as applicable. Update the draft commands and API examples to match the release. Publish the target and catalog support matrix, known limitations, and deployment instructions.
4. Review the [v1 release criteria](Tertium-Design.md#release-acceptance-criteria) against evidence from every target. Keep test results with the tested revision and renderer versions.

### Release gate: 100,000 records

Run the [100,000-record workload](M1-M5-improvements.md#51-release-performance-gate) on each release target with the release build. Include physical Android and iOS devices. Keep the full dataset in Rust and bound the renderer window. Test scrolling, sorting, filtering, editing, validation, and draft retention. Record load time, memory, frame times, interaction latency, and bridge traffic with the revision, device, and renderer versions. Compare results with approved budgets on reference devices. Investigate regressions before release. Earlier prototype results do not replace this check.

**Exit check:** Release only after every design criterion and the performance gate pass. A schema pass alone does not prove portability. An app-specific host patch does not count as a fix.

## After v1

The plan does not include more app languages or renderer targets, `FlexBox`, general fragment reuse, additional device capabilities, a hosted build service, or framework-owned offline sync. The [design roadmap](Tertium-Design.md#roadmap) tracks those proposals.

# Tertium M1–M5 improvements

**Status: Rust, Web, and iOS Simulator tests passed.** The numbered sections record the original problems and implementation decisions. Source line numbers refer to the pre-refactor revision `d7927c2`. For current signatures and messages, use the code and [shared fixtures](../tests/session/).

The [manifesto](Manifesto.md) sets the boundary. Rust owns application behavior. An upstream renderer owns live input and actual controls. Each new host must supply platform mechanics, not another copy of the session algorithm.

## Resume here

Start revision: `a051dd7`. Rebuild `ttm` from this checkout. In each standalone app, run `ttm check` before `cargo test --locked`. Do not mix pre-refactor hosts and controllers.

| Work | State and next check |
|---|---|
| 1. Baseline | Before edits: 54 workspace tests, 5 standalone sample tests and 8 Web tests passed. An isolated `d7927c2` starter took 2.90 s for the first `ttm check` and 0.095 s for a repeat (local dependency cache). |
| 2. Generated app | CLI and starter migrated. Two validation app tests passed. A fresh starter took 3.16 s for the first check and 0.44 s for a repeat. These are debug builds, not performance budgets. Investigate the slower repeat before adding caches. |
| 3. Typed state | Authoring crate owns typed state. Session uses boxed factory callbacks. Approval and portfolio migrated. Their 3 and 4 Rust tests passed respectively. |
| 4. Local bridge | Rust, Web and Swift use a deferred wake. Shared fixtures and Web regressions passed. The [HTTP trial](../samples/http-trial/README.md) measured transport costs separately. Its native integration test also woke a real session from a loopback response. No HTTP runtime dependency entered the framework. |
| 5. Catalogs | Generic compiler and Rust catalogs integrated. Web and iOS share `tests/extend-starter.py`. External Rating and the [app-owned portfolio plot](../samples/portfolio/src/controls.rs) worked in both browsers and on the iPhone 17 Simulator. |

### Evidence and next steps

- **Rust:** `cargo test --workspace --locked` passed 68 tests, including iOS bridge stress checks for 256 sessions and 512 responses. The three standalone samples passed 9 more. Workspace Clippy with warnings denied, formatting, and `python3 scripts/check-a2ui.py` passed.
- **Web:** `npm --prefix hosts/web test` passed 10 tests. The generated starter, approval list, and portfolio suites passed in Chromium and Firefox. Tests include a stale tab across two builds, an invalid preview edit, a source ID change, deferred wakes, and fault handling.
- **iOS:** On `macvm`, 4 Swift core tests, the renderer probe, and 13 generated app tests passed. The portfolio localization test also passed in dark mode with extra-extra-large text. The iOS generator now expands local schema references so Swift can bind nested action labels. See [results and screenshots](iOS-Status.md#m1m5-refactor-verification). VoiceOver remains open.
- **Session diagnostics:** [Opt in at build time](user/build-and-deploy.md#diagnose-session-errors) with `TERTIUM_SESSION_DIAGNOSTICS=1`. The Web preview and native bridge tests passed with logging enabled and disabled. Neither bridge changes its responses.
- **HTTP:** No framework transport selection is pending. [Apps choose their own client and runtime](user/async-io.md). Revisit the 1,839,320-byte Linux trial increase only if Tertium proposes a built-in client. It does not measure the wake mechanism or mobile app size.
- **Remaining scope:** Android still requires a compatible renderer. Keep signed device links, manual accessibility, and the 100,000-record release gate open. No optional server, new renderer, or guide rewrite belongs to this refactor.

## Decision record

| Sections | Decision |
|---|---|
| 3.1 | Match all artifacts at build time. Remove runtime session versioning, automatic recovery, and replay. Stop on fatal faults and warn before explicit restart. |
| 3.2–3.3 | Break pre-release APIs. Migrate all samples to one generated route path, Rust seeds, and one contract helper. No compatibility layer. |
| 3.4 | Defer the server and endpoint integration. Focus on the UI framework. |
| 4.1–4.3, 5.2 | Use ordinary typed field assignments, page-local state, and a session-owned app. Keep JSON at boundaries. |
| 4.4–4.5 | Wake-driven futures, application lifecycle hooks, and a measured trial of Fetch plus native Rust I/O. |
| 4.6 | Read the pinned A2UI Basic Catalog directly. Generate custom catalogs and event types from Rust declarations. No hand-authored catalog JSON or control-name branches. |
| 5.1, 6 | Keep performance in [Milestone 8](Plan.md#release-gate-100000-records). Defer guide cleanup until a working v0.9 library. |

These decisions supersede earlier requirements for recovery, session versioning, and handwritten catalogs. The [plan](Plan.md) and [design](Tertium-Design.md) distinguish the UI work from the deferred server.

## 3.1 One local session contract

**Problem.** Web and Swift reconstruct missing responses with snapshots, baseline models, and recursive draft comparisons. Every new host must reproduce that policy, even though both bridges return synchronously in process.

**Current code.** `crates/tertium-session/src/page.rs:172–219,520–569,589–749` defines snapshots, recovery, and dispatch. Compare `hosts/web/src/react/host.tsx:100–177,199–257` with `hosts/ios/Sources/GeneratedApp.swift:171–311`. Both hosts keep a second model largely for recovery.

### Release boundary

Today `crates/tertium-session/src/lib.rs:34,151–153` compares the supplied number with `3` and returns `VersionMismatch` on inequality. Web duplicates `3` in `hosts/web/src/react/host.tsx:12`. Swift passes `3` at `hosts/ios/Sources/NativeSession.swift:13`. There is no negotiation, migration, or alternate implementation. The guard can catch mixed artifacts, not incompatible changes that kept the same number.

**Decision:** Guarantee one matched build, not a stable cross-release host ABI. `ttm` must generate the host, bridge bindings, and app with the same Tertium release. A Rust binary alone cannot prove that Swift declarations or cached JavaScript match it.

1. Check the resolved Tertium crates against the CLI release at build time. Use the same checkout for development path dependencies. Reject mixed sources or releases before packaging.
2. Regenerate host sources and headers on upgrades. Relink native libraries. Publish Web JS and WASM as one immutable, content-addressed asset set. Switch the HTML entry last. Keep old assets available to existing tabs.
3. Remove `APP_SESSION_VERSION`, `VersionMismatch`, and all `open(version)` arguments. Update `crates/tertium-compiler/src/generate.rs:262–280`, the Web template, Swift, C header, bridges, and sample calls together.
4. Replace mismatch unit tests with mixed-build rejection and clean upgrade tests. Test a stale Web tab across deployment. Do not offer independent host upgrades. Revisit negotiation only for independently distributed hosts.

Keep the upstream A2UI version `1.0`, schema pins, and renderer versions. Session IDs identify running instances, not releases. Sequence numbers detect ordering faults, not versions.

### Local operations

Use one owner thread per session. Serialize events there. Never enter Rust recursively. A background completion can schedule work, but cannot touch a session handle.

| Operation | Input | Output |
|---|---|---|
| `open` | Platform wake registration from 4.4 | Opaque handle and session ID, or initialization error |
| `dispatch` | Handle and one event | Exactly one ordered batch, including for an empty result, or an error |
| `close` | Live handle | Invalidate wake registration, cancel work, drop state and free the handle once |

The handle identifies the session. Keep `sessionId` in responses and asynchronous results to detect misrouted completions. Use positive `u32` IDs. Reserve page `0` for startup. Never reuse an ID within a session. Fail on overflow.

Proposed JSON fixtures follow. Each line is one message. The objects inside `messages` use the pinned A2UI format, not a new patch language.

```json
{"kind":"startup","path":"/","foreground":true}
{"sessionId":7,"sequence":1,"history":{"mode":"replace","path":"/"},"mount":{"state":"page","pageInstanceId":1,"pattern":"/","surfaceId":"validation_form"},"messages":[{"version":"1.0","updateDataModel":{"surfaceId":"validation_form","path":"/","value":{"reference":"","status":""}}}],"requests":[]}
{"kind":"attached","pageInstanceId":1}
{"sessionId":7,"sequence":2,"messages":[],"requests":[]}
{"kind":"action","pageInstanceId":1,"surfaceId":"validation_form","sourceComponentId":"submit","name":"check_reference","context":{"reference":"AB"}}
{"sessionId":7,"sequence":3,"messages":[{"version":"1.0","updateDataModel":{"surfaceId":"validation_form","path":"/status","value":"Enter at least three characters."}}],"requests":[]}
```

The fixture runner inserts the checked `createSurface` object from `samples/validation-form/app/index.t.json` before the first update. Remove its `dataModel` in the migrated fixture. In production, Rust supplies that document as `messages[0]` on every page mount. Do not generate a second host registry. Only Web preview can substitute a checked document by `mount.pattern`. Apply the initial Rust model at `/` before showing the page. Never send a root replacement after attachment.

```json
{"kind":"navigate","path":"/approvals","mode":"push"}
{"kind":"lifecycle","foreground":false}
{"kind":"wake"}
{"sessionId":7,"sequence":9,"messages":[],"requests":[{"pageInstanceId":1,"requestId":4,"kind":"storageGet","key":"approval-filter"}]}
{"kind":"result","sessionId":7,"pageInstanceId":1,"requestId":4,"requestKind":"storageGet","outcome":{"kind":"missing"}}
```

These are independent examples, not a continuation of sequence 3. Retain the storage and delay variants at `crates/tertium-session/src/page.rs:78–170`. Validate the result family before resuming its future. Every batch affects at most one active page. A mount supersedes old-page updates and requests. Do not deliver them to the replacement.

### Rust responsibilities

1. Move event decoding, result validation, and A2UI update construction into `tertium-session`. Share one codec between WASM and native bindings.
2. Resolve routes and access in Rust. Keep `push`, `replace`, and `traverse`. Use `traverse` for an existing history entry, not another push.
3. For synchronous history adapters, combine `RouteRequest` and `RoutePage` into one response. Remove the `routeCommit` round trip from `routing.rs:125–188,326–366` and `page.rs:589–629`.
4. Commit the new page before returning the batch. Invalidate old work first. Return `mount.state` of `page`, `forbidden`, or `notFound`. Never send protected content for the latter two.
5. On a stale result, return an empty batch. Reject malformed actions, wrong sources, and wrong result families without calling app code. Distinguish recoverable input rejection from fatal bridge errors.
6. Keep the last sequence as a fault detector, not a recovery cursor. An input rejection consumes no sequence number. A valid empty batch consumes one.

**Trade-off:** A history failure after Rust commits is fatal. If a target requires an asynchronous history decision or can veto navigation, retain the existing acknowledgement for all hosts. Prove Back, redirects, and sign-in resume before removing it. Native gesture cancellation must occur before dispatch, not after Rust commits.

### Host responsibilities

1. Queue one event. Call `dispatch` once. Validate the session ID and next sequence before any effects.
2. Apply the history operation once. For `traverse`, reflect the resolved path without adding an entry.
3. On a mount, cancel old platform work and dispose of the old surface. Install the selected document or the error view.
4. Pass `messages` to the upstream processor in one UI transaction. Attach the view and enqueue `attached` once per page.
5. Start each request once. Enqueue results later. Never call the session from inside the current dispatch.
6. On a broken bridge, sequence gap, duplicate response, failed history operation, or rejected renderer batch, stop. Disable actions, cancel pending work, and release the session. Offer an explicit restart. Do not retry a write or promise that it failed.

Remove `recover`, recovery-only `tick`, watermarks, baseline copies, recursive reconciliation, and skipped-effect tracking. Keep live renderer state across view recreation. A view recreation is not a bridge failure. Never reconstruct drafts from Rust. Move content language to an explicit optional batch property such as `languageTag`. Do not infer it from a baseline or a live field.

### Fatal faults and unsaved edits

**Decision:** Accept possible loss of unsaved edits on explicit restart after an unrecoverable bridge fault. The framework does not require draft persistence. Apps can opt in.

A local function return does not normally disappear. The original Web and Simulator tests deliberately suppressed a response. The new fault tests check shutdown without replay. Neither test measures a production failure rate.

| Situation | Response |
|---|---|
| Invalid form, server timeout, offline device, storage quota, denied access | Normal typed error. Keep the session and draft. No restart. |
| Late completion, background return, view recreation | Ignore stale work or reattach the same live renderer. No draft reset. |
| JS throws or Swift cannot decode a response after Rust has already changed state | The host cannot know which effects remain safe. Stop the session. |
| The renderer accepts one update and rejects the next, or browser history throws after route commit | The UI and Rust can disagree. Stop rather than repeat actions or navigation. |
| Host bug dispatches a batch twice or skips one | Detect the sequence fault before applying the next batch. Stop and report a diagnostic. |
| OS kills the process, browser tab reloads, or native code crashes | No live session remains to recover. Only previously persisted drafts can survive. |

Example: a user types a note, then submits a different action. Rust commits a change, but the host cannot apply the response. The unsent note exists only in the renderer. A Rust snapshot cannot recreate it. If safe, keep the last view read-only and let the user copy text before restarting. Do not log draft contents. Warn that restart discards unsaved changes and a prior submission may already have succeeded. Apps with stronger requirements must save drafts before failure and reconcile uncertain writes with their service.

**Tests.** Add shared input/output fixtures under `tests/session/`. Run them against Rust and each host adapter. Include stale results, wrong source, repeated attach, duplicate response, failed history, and a gap before a storage write. Assert zero repeated writes and no new dispatch after a fatal fault. Test normal draft preservation separately. Replace only the recovery assertions in `hosts/web/tests/approval-list.mjs:166–271` and `samples/ios-probe/ProbeTests/ApprovalUITests.swift:112–124`. Preserve the long refresh and lifecycle tests.

## 3.2 One way to run an app

**Problem.** The original form uses hand registration and direct dispatch. Generated apps use routes and events. JSON seeds, Rust seeds, and separate handler registries multiply the combinations each host must support.

| Current location | Proposed change |
|---|---|
| `samples/validation-form/src/lib.rs:24–40` | Convert the form to a generated project with one `/` route. Keep the exact upstream intake fixtures separately. |
| `crates/tertium-compiler/templates/starter/app/index.t.rs:1–18` | Use the same typed form as the sample. Test the starter as an external app. |
| `crates/tertium-macros/src/lib.rs:190–465` | Require a model and explicit access. Generate one factory and one typed action adapter. Treat `load` and `access` as hooks, not renderer actions. |
| `crates/tertium-session/src/lib.rs:118–242`, `page.rs:495–519,571–588,643–681` | Remove the direct handler map, `dispatch(Action)`, and legacy reopen path. Keep an explicit closed state after removing the map. |
| `hosts/web/bridge/src/lib.rs:34–80`, `hosts/ios/bridge/src/lib.rs:38–96` | Remove legacy dispatch, recovery, and reopen exports. Update `hosts/ios/bridge/tertium_ios.h` and `hosts/ios/Sources/NativeSession.swift:23–39` together. |
| `hosts/web/src/react/host.tsx:48–88,369–380,434–438` | Remove the optional legacy shell and `reopenForTest`. Exercise a real navigation away and back. |

Use `Model::default()` once per page instance. Supply initial values from Rust. Reject `createSurface.dataModel` in generated model-backed pages with a migration diagnostic. Keep static labels in A2UI. Preserve independent upstream wire fixtures with JSON data for renderer intake. Do not rewrite the Basic Catalog.

Allow ordinary `fn` and `async fn` controller methods. Both receive a typed context and return `()`. Generate an immediately ready future for a synchronous handler. Do not expose a second dispatch API. A missing `load` means no work. A missing app state type means `()`.

**Exit:** Run `AB` then `ABC` through the generated starter on both hosts. Assert one mount, no field replacement, no cursor jump, and only `/status` updates. Update the Web example command and iOS probe before deleting the old exports. Keep the renderer-only probe independent of the app.

## 3.3 Simplify contract extraction and builds

**Problem.** The CLI writes `pages.rs` without registration, runs a helper, then writes it again with registration. Metadata matching depends on discovery order. A screen-only edit must not force another Rust build.

**Keep the Rust compiler.** It resolves aliases, imported models, derives, and nested types. A source parser duplicates that work and misses valid Rust. The helper runs application code. Treat `ttm check` as a trusted build, not a sandbox for arbitrary projects.

1. Split `crates/tertium-compiler/src/generate.rs:74–159,235–294` into stable `.tertium/pages.rs` and target-only `.tertium/registry.rs`. Keep generated destinations at `generate.rs:162–233`.
2. Include `registry.rs` only for WASM and native UI builds. The host metadata executable must compile from a clean directory without this file.
3. Keep one small `tertium-contract` binary. Emit a map keyed by route pattern. Return types and handler signatures, not sample values. Never construct `App`, run `load`, or read storage for metadata.
4. At `crates/tertium-compiler/src/main.rs:71–122`, reject missing, extra, or duplicate keys. Match by pattern instead of `zip`. Report the controller, screen, component, and expected type.
5. Write generated files only when bytes change. Let Cargo manage Rust dependencies. Do not add a persistent contract cache or a daemon.
6. In `main.rs:134–241`, reuse contracts in memory for screen-only edits. Recheck each affected screen. If action sources change, rebuild registration. If only text changes, refresh the document without Cargo. Keep the last valid preview on error.

Proposed internal helper output, not an app-authored schema:

```json
{"pages":{"/":{"access":"public","model":{"reference":"string","status":"string"},"actions":{"check_reference":{"reference":"string"}}}}}
```

Retain optional access-hook and sign-in metadata for protected projects. Use Rust structs with Serde for this envelope. Reject malformed helper output. Add tests for an imported field type, a route reorder, and a controller type change. Count helper and WASM invocations for a label edit: both must be zero. Record cold and warm `ttm check` times before and after the split.

## 3.4 A typed API without a Tertium server framework

**Problem.** Milestone 7 proposes a server framework. The actual developer need is to call an existing Rust service without duplicating types, URLs, or schema files.

**Deferred.** Do not implement server tooling, endpoint generation, or a framework adapter in this refactor. The following comparison is for future reference only. The client transport trial in 4.4 requires only a test endpoint.

| Choice | Benefit | Cost |
|---|---|---|
| Axum | `Router`, typed extractors, `Json<T>`, and Tower middleware fit a small optional adapter. | Shared structs alone do not define HTTP methods, URLs, or error mapping. |
| Actix Web | Typed extractors and responders suit teams with existing Actix services. | A second registration adapter adds maintenance before the contract proves useful. |
| Rust RPC such as tarpc | A shared trait gives typed operations and generated clients. | Browser transport, HTTP interoperability, and deployment require separate decisions. It is not a direct REST adapter. |

### Proposed first integration

```text
contracts/   Rust DTOs, public errors, endpoint declarations, Serde only plus a tiny contract trait
client/      Tertium pages and a portable transport
server/      Axum, authentication, authorization, database and private types
```

Both client and server depend on `contracts`. Neither depends on the other. Reuse an existing public model directly if its complete wire shape is safe. Never export a database row just to avoid a DTO.

```rust
// contracts/src/lib.rs — proposed API, not an existing crate
pub struct ListApprovals;
impl Endpoint for ListApprovals {
    type Input = Filter;
    type Output = Vec<Approval>;
    type Error = ListError;
    const METHOD: Method = Method::Post;
    const PATH: &'static str = "/api/approvals/list";
}

// server: the adapter checks the handler signature against the same endpoint
let router = register::<ListApprovals, _>(router, list_approvals);

// client: infers Result<Vec<Approval>, CallError<ListError>>
let rows = api.call::<ListApprovals>(Filter { text }).await?;
```

Use one JSON request and one JSON response for the first proof. Example: `POST /api/approvals/list` with `{"text":"travel"}` returns `200` and `[{"id":"travel-17","title":"Travel"}]`. Map a declared validation error to `422` and a typed error body. Distinguish `401`, `403`, transport failure, invalid responses, and server failure. Authenticate requests on the server. Never retry mutations automatically.

The adapter supplies a typed input to a server handler and serializes its typed result. Server middleware supplies the verified user. The client supplies the base URL and authentication policy. Keep secrets and runtime dependencies out of `contracts`. Start with fixed paths and JSON bodies. Defer path templates, streaming, and route discovery.

**What `ttm build` does:** Build the selected client with Cargo. Type inference comes from `Endpoint`, not inspection of Axum source. For an opted-in workspace check, compile the server registration separately on the build host. Do not build a server for every UI target. Do not generate OpenAPI, Swagger, JSON Schema, or a second DTO tree. A shared model alone cannot tell the client which operation to call.

**Proof:** Change `Approval.title` to a number. The unmodified UI binding must fail `ttm check`. Change the handler return type. The server must fail compilation. Test an older deployed response separately: shared source does not guarantee wire compatibility across releases. Inspect the WASM and native client dependency trees for server crates.

No framework choice or server deliverable is required for the UI refactor. Revisit `Plan.md` Milestone 7 and `Tertium-Design.md:51–57,78` separately.

## 4.1 Typed reads and updates

**Problem.** Named, typed destinations already exist at `crates/tertium-compiler/src/generate.rs:162–233`. The missing guarantee is different: `ActionContext<Model>` accepts arbitrary paths and JSON at `crates/tertium/src/context.rs:9–42`.

Keep route generation. Replace the public `read(path)`, `patch(path, Value)`, and `update(Vec<...>)` APIs. Do not expose a raw patch escape hatch in the first typed API.

```rust
#[derive(Default, Clone, PartialEq, PageModel)]
struct Model {
    filter: String,
    rows: Vec<Row>,
    status: String,
}

let count = ctx.read(|m| m.rows.len());
ctx.update(|m| {
    m.rows = rows;
    m.status = message;
});
```

**Decision:** Use `read<R>(&self, f: impl FnOnce(&M) -> R) -> R` and `update(&self, f: impl FnOnce(&mut M))`. Do not generate public setters. Keep both borrows synchronous. Do not let references escape or permit nested context access during a borrow.

1. On the first `update` in a dispatch turn, clone the bounded visible model into a temporary `Option<M>`. No clone for reads or empty turns. Mutate the live model directly. Subsequent reads see the edits.
2. Extend `crates/tertium-macros/src/lib.rs:14–61` to generate top-level field comparisons with `PartialEq`. At the end of the turn, serialize only unequal fields in declaration order. Drop the temporary copy before returning. Never clone app state, local state, or the canonical record set.
3. On serialization failure, stop before returning a partial batch. For a nested object or collection, publish the changed top-level field as a unit. Keep drafts outside collections that refresh together.

**Cost:** Plain `&mut M` does not report assignments. A `Vec<Row>` in the visible model incurs a clone and potentially a comparison on a status change. Keep only the current window there. Measure before adding optimizations. Do not replace this with JSON diffing or per-host baselines.

Equal final values produce no patch. Assigning the same empty string does not clear a nonempty renderer draft. If a workflow needs explicit reset, specify a separate typed reset operation before implementing that workflow. Do not overwrite untouched drafts.

**Tests:** Compile-fail on `m.statsu = message`, `m.rows = false`, an escaping borrow, and an invalid action argument. A status-only update must not serialize rows. Keep JSON pointers inside generated output only. Reject unsupported Serde renames or generate the same wire names for descriptors, seeds, and updates.

## 4.2 Approval state independent of displayed text

**Problem.** `samples/approval-list/app/approvals/index.t.rs:30–57,95–132` uses English status strings as concurrency and retry flags. A translation can change behavior.

Use page-local Rust state for facts that the renderer does not need. Keep `Model` from 4.1 for visible values. Proposed controller shape:

```rust
#[derive(Default)]
enum LoadState {
    #[default]
    Idle,
    Loading,
    Failed { filter: String },
    Ready,
}

type Ctx = ActionContext<Model, App, LoadState>;

async fn refresh(ctx: Ctx, filter: String) {
    if ctx.local(|s| matches!(s, LoadState::Loading)) { return; }
    let retry = ctx.local(|s| matches!(s, LoadState::Failed { filter: old } if old == &filter));
    ctx.local_mut(|s| *s = LoadState::Loading);
    ctx.update(|m| m.status = loading_text());
    let result = fetch(&filter, retry).await;
    finish(&ctx, filter, result);
}
```

`loading_text`, `fetch`, and `finish` are sample helpers. `finish` maps success to `Ready`, including empty results. It maps failure to `Failed { filter }`. Set rows and localized status together. Never write the filter on completion. For the sample, keep one fetch active. Do not add framework-wide action suppression.

Reserve `Loading` before startup storage access. Restore a saved filter before enabling input, or omit the restore if the user already edited it. Do not blindly patch a live draft after an asynchronous read. Test delayed storage, duplicate refresh, changed filter after failure, locale change during fetch, and navigation away.

## 4.3 Session-owned app state

**Problem.** `samples/approval-list/src/lib.rs:10–25` and `samples/portfolio/src/locale.rs:12–25` store login and language in thread-local cells. Two sessions on one UI thread can share them.

Create one application object per successful `open`. Use `crate::App` in generated code. Declare `pub type App = ();` in the starter. Apps with state replace the alias with a struct. No reflection or lookup by string.

```rust
#[derive(Default)]
pub struct App {
    user: Option<User>,
    locale: Locale,
}

ctx.app_mut(|app| app.user = Some(user));
let locale = ctx.app(|app| app.locale);
```

Use `ActionContext<M, A = (), L = ()>`. `M` is the typed visible model. `A` is app state. `L` is page-local state from 4.2. The page macro must accept the context alias in 4.2. Generate a typed assignment and let Rust resolve the alias. Do not parse its spelling to infer the model. Require explicit `model = Model` and `local = LoadState` for that page.

Create `A::default()` in the generated session factory at `generate.rs:235–280`. Pass the same scoped app handle to startup, access checks, lifecycle, and page factories. Replace static function pointers that lack state in `crates/tertium-session/src/routing.rs:67–98` with factories that accept that handle. Use one owner-thread `Rc<RefCell<A>>` behind scoped methods. Keep the public context free of raw `Rc` and `RefCell`. Give access checks read-only app access. Recheck the destination after sign-in.

Create `M` and `L` per page. Invalidate old contexts before dropping pending futures. Do not expose a cloneable raw app handle to detached work. On close, drop all session-owned state. On sign-out, clear account-specific state explicitly. Never serialize `A` or `L` for the renderer.

**Exit:** Open two sessions on one thread. Sign in and change language in one. Navigate, close, and reopen it. Assert isolation, retention across routes, reset across sessions, and no mutation from a late result.

## 4.4 Async execution and wake-up

**Problem.** `crates/tertium-session/src/page.rs:255–294,682–691` polls with `Waker::noop()`. A future can become ready independently and wait forever for another UI event.

| Option | Advantages | Disadvantages |
|---|---|---|
| 1. Host requests only | Simple event loop. No runtime dependency. Storage and delay already work. | Every new async capability needs a supported completion path. Ordinary futures can stall silently. |
| 2. Wake-driven futures | Rust libraries can notify the session without user input. Hosts implement one scheduling primitive. | Requires thread-safe wake registration, cleanup, fairness, and a compatible I/O driver. |

**Decision: option 2.** A real waker solves scheduling. It does not provide sockets, a timer reactor, or a Tokio runtime. Do not claim that arbitrary native libraries work in WASM.

### Minimum design

1. Keep page futures local and non-`Send`. Poll new work once before returning the initiating batch. Keep typed host requests for platform storage.
2. Add `crates/tertium-session/src/wake.rs`. Implement `std::task::Wake` with an `Arc` containing only a thread-safe scheduler token and pending/closed flags. Never share page state or a raw session pointer with workers.
3. On wake, atomically mark pending. Only the first wake posts a deferred owner-thread notification. Never dispatch inline. Use a stable registration ID, not a freed handle.
4. On delivery, resolve the live registration. Clear pending **before** polling. A wake during polling must schedule another turn. Ignore notifications after close.
5. Use one session waker and one bounded pass over active futures per turn initially. Keep the existing task limit. Do not spin until all tasks are ready. Yield to input and painting between repeated wakes.
6. For host results, record the outcome and poll in the current turn. Do not require an extra wake. On page replacement, drop its futures and cancel outstanding platform requests.
7. On close, mark the token closed, unregister it, then drop futures and release the handle. A queued callback must resolve to nothing after unregister.

| Host | Only required scheduling operation |
|---|---|
| Web | Schedule a browser task on the owning event loop. Keep JS objects in the local registration table. Do not use an unbounded microtask chain. |
| SwiftUI | Post the registration ID to the main queue. Resolve it on the main actor. |
| Compose, WinUI, GTK | Post the ID to the UI dispatcher. Never poll Rust futures from the completion thread. |

**Decision: provide the wake mechanism only.** Apps own their transport and any I/O runtime. The [HTTP trial](../samples/http-trial/README.md) used browser Fetch and a native Rust client on a shared runtime. These are examples, not framework dependencies. The separate native integration test verified that real I/O can wake a session.

Build the same release sample with and without HTTP. Record compressed Web assets, native binary sizes, startup time, idle memory, and worker counts. Use a delayed test endpoint. Exercise success, timeout, background return, route replacement, session close, and two simultaneous sessions. Closing one must not stop the other. Repeat open and close to detect resource growth. Require no UI stalls, leaked tasks, or late mutations. Record the size differences as trial evidence. They do not block the wake mechanism.

**Tests:** A pending future completes with no click, timer request, or lifecycle event. Multiple wakes coalesce. A wake during polling is not lost. A worker completion after close is harmless. Navigation cancels the old task. A self-waking task does not starve a button click. Test a real HTTP round trip separately from a synthetic future.

## 4.5 Application lifecycle

**Problem.** `crates/tertium-session/src/page.rs:333,629` records a Boolean but exposes no app notification. The original [lifecycle guide](user/app-lifecycle.md) expects the application to react to return from background.

Add a typed `Lifecycle::{Foregrounded, Backgrounded}` hook to the app definition. The initial `startup.foreground` sets the baseline without a transition callback. Rust compares subsequent signals with the last state. Notify the app once per change, even before a page mounts. Store this state on the session, not the page.

```rust
fn lifecycle(&mut self, event: Lifecycle) {
    if event == Lifecycle::Foregrounded { self.refresh_due = true; }
}
```

After the app hook returns, invoke an optional page `async fn foreground(ctx: Ctx)` for an attached page. Use the ordinary task path. The page can consume `refresh_due` and refresh stale rows. If no page is attached, let `load` consult that flag. Do not queue a second automatic load. Do not promise a final background callback.

Map `document.visibilityState` in `hosts/web/src/react/host.tsx:301–307` and scene phase in `hosts/ios/Sources/GeneratedApp.swift:51–55,124–132`. For v1, retain the existing Swift mapping of inactive and background to non-foreground. Document that a transient interruption can trigger a return.

**Milestone 3 gate:** Send `active → inactive → inactive → active`. Expect two app callbacks, one foreground opportunity, one original load, and no second submission. Preserve the route, draft, and page ID. Recreate the view without an app callback. Restart the process with a new baseline. Test two sessions independently.

## 4.6 The compiler must not know control names

**Problem.** `crates/tertium-compiler/src/screen.rs:241–270,340–355,461–495,533–538` knows specific child properties, grid actions, and data shapes. `schema.rs:13–21,102–107` also embeds the Tertium catalog. A new control must not require compiler changes.

**Correction:** The earlier `controls.json` example was a proposed Tertium sidecar, not an A2UI catalog. Remove that proposal. Neither Basic nor custom control authors must maintain a second JSON description.

### What the build can discover

The pinned Basic catalog already contains machine-readable JSON Schema. Read `vendor/a2ui/catalogs/basic/v1/catalog.json` directly. For example, lines 485–529 describe a picker through `allOf`, nested option labels, and `DynamicStringList`. The compiler can follow those references without a `ChoicePicker` branch.

The existing Tertium catalog is different in one important respect. `catalogs/tertium/v1/catalog.json:16–35` describes `data` as a `DataBinding`. That validates the binding expression, not the type of the record at the target path. The list of action names and labels does not specify that the renderer emits `{row_id: string}`. Neither Swift nor React implementation code reliably supplies those missing types to a generic schema reader.

### Rust is the source of truth for custom controls

Declare the portable contract once in Rust. Use the same model descriptor machinery as page bindings. This example proposes marker types and a derive, not a second renderer API.

```rust
#[derive(PageModel)]
struct RowEvent { row_id: String }

#[derive(Control)]
struct DataGrid {
    data: Binding<Grid>,
    actions: Vec<NamedAction<RowEvent>>,
}

#[derive(Control)]
struct VisibilityContainer {
    visible: Dynamic<bool>,
    child: ComponentId,
}

// One explicit package export. The build discovers members through this export.
tertium_controls::catalog!("https://tertium.dev/catalogs/tertium/v1/catalog.json",
                           [VisibilityContainer, DataGrid]);
```

Move the shared `Grid` shape from `samples/portfolio/src/portfolio.rs:30–58` into the control package. The sample constructs that type. `Binding<Grid>` produces the standard `DataBinding` reference and the Rust target descriptor. `NamedAction<RowEvent>` describes the existing name and dynamic label properties plus the emitted payload type. Do not add payload metadata to the A2UI wire document.

### Build steps for Basic and custom catalogs

1. In `crates/tertium-compiler/src/controls.rs:20–49,81–104`, load the pinned Basic package and explicitly imported control packages. Discover custom exports through the same helper as 3.3. Do not scan arbitrary dependencies or execute renderer implementations. Use one registry keyed by `(catalogId, component)`.
2. For a Rust package, generate a standard `catalog.json` under `.tertium/catalogs/` and private type descriptors in the helper output. Emit `$id`, `catalogId`, `protocolVersion`, `components`, and required definitions. Validate against the pinned A2UI catalog schema. Bundle the generated catalog for each renderer. Never ask authors to edit the outputs. Keep the old Tertium catalog as a compatibility fixture until generated schemas pass the same screens and rejection tests.
3. For both kinds of catalog, resolve local `$ref` targets with cycle guards. Walk `allOf`, object properties, and array items. Use the schema validator to select applicable alternatives. Recognize canonical A2UI roles by resolved URI, not property names. Preserve the role before expanding a reference. See `vendor/a2ui/specification/v1_0/json/common_types.json:7,78–112,156–209,302`. Use `ComponentId` and `ChildList` for edges, `Dynamic*` for value types, and `Action` for handler context. For repeated templates, check relative paths against the item type. Never guess a binding type from example data.
4. Merge extra Rust descriptors only where the standard schema lacks semantics. Replace `Action::GridRow` with generic event payload checking. Reject missing or ambiguous type information for a used binding or event. Identify package, component, and property. Keep structural schema validation separate from model checks and renderer availability. Remove fixed catalog insertion in `schema.rs`. Reject conflicting IDs and missing target implementations. Resolve renderer entries relative to their package. No Basic sidecar or handwritten JSON schema is required.
5. Replace the fixed Web copy list in `crates/tertium-compiler/src/generate.rs:342–352` with package entry generation. Keep the generic host files. Remove the iOS rejection at `generate/ios.rs:18` only after Swift registration works.
6. For Swift, generate one registry source and include declared local Swift sources in the generated target. Bind each entry to the upstream catalog factory contract. Replace special row callbacks in `hosts/ios/Sources/GeneratedApp.swift:20–24,151–160` with a generic action sink carrying source, name, and typed payload at the adapter boundary.

**Basic proof:** Run `TextField`, `ChoicePicker`, nested `ChildList`, and button payload fixtures through the generic walker. Rename a control in a synthetic catalog without changing its property schema. Its binding checks must remain identical. Keep renderer support checks separate from this synthetic test.

**External proof:** Build a separate `Rating` package with a numeric binding and `rated { value: number }` event. Import the package into the app and include its catalog export in the generated helper inputs. Run Web and iOS. Reject a missing Swift entry, a string handler argument, and an invalid binding. Change the control name in the package and app without changing compiler or host code. Keep the portfolio tests green. No compiler production code can match `DataGrid`, `PerformancePlot`, `VisibilityContainer`, or `Rating` by name.

## 5.1 Release performance gate

**Deferred to [Milestone 8](Plan.md#release-gate-100000-records).** Do not build this fixture or set device budgets during the refactor.

**Problem.** An earlier 100,000-record prototype ran satisfactorily on physical Android hardware. That result does not measure the current model copy, renderer, or transport costs.

`crates/tertium-session/src/page.rs:700–715` clones the committed JSON model on updates. `hosts/web/src/react/data-grid.tsx:89–109` and `hosts/ios/Sources/PortfolioControls.swift:57–74` iterate the supplied rows. Do not give either renderer 100,000 rows.

Add a release fixture under `samples/market-benchmark/`. Generate 100 dates × 1,000 symbols deterministically. Keep date, symbol, company, open, high, low, close, and volume in Rust. Key records by date and symbol. Sort and filter in Rust. Publish only a bounded row window, total count, and position. Keep scroll and focus local. Request another window near its edge, not per pixel. Use a generation number to discard obsolete window results.

Run these checks on the release Web browsers and physical Android and iOS devices. Repeat for each future release target. Record build flags, revision, renderer version, device, OS, viewport, and window size.

| Workload | Required observation |
|---|---|
| Cold start and first usable window | Time, peak memory, initial payload bytes, and rendered row count |
| Continuous scroll, sort, and date/symbol filter | Frame-time distribution, input latency, window request count, and peak live rows |
| Invalid price, corrected save, and cancel | Field error, stable row identity, retained focus and position, and no unintended commit |
| Slow refresh during edit | No draft replacement or stale commit. Record update bytes and input latency. |
| Status-only update | No row serialization, full dataset copy, or row remount |

Run at least five cold starts and collect at least 100 interactions for latency percentiles. Report median and p95 interaction times. Keep raw measurements with the release evidence. Compare the same workload and hardware across revisions. Reject unbounded row growth, data loss, or whole-dataset transfer regardless of speed. At Milestone 8, approve numerical budgets before declaring a pass. Do not invent results from the earlier prototype.

## 5.2 Keep JSON at the boundaries

**Problem.** The runtime uses JSON as both application state and transport. This permits invalid writes and makes a status change depend on the size of unrelated data.

| Owner | Representation | Conversion point |
|---|---|---|
| Application | Rust records, services, session state | Never serialize the whole app |
| Page | Typed model `M` and local state `L` | Serialize visible fields once at mount, then dirty fields only |
| Action wrapper | Named Rust payload | Decode once after source and page checks |
| Compiler | Rust metadata structs | Private helper output and local catalog files |
| Renderer | Standard A2UI document and native renderer state | One batch across the bridge. No host baseline. |
| Optional service | Shared public Rust DTOs | HTTP request and response only |

Replace `Mailbox.model: Value`, string-pointer reads, and `patch()` at `crates/tertium-session/src/page.rs:221–238,311–321,700–781`. Store a typed page behind a small internal trait object. The generated factory captures `Rc<RefCell<PageState<M,L>>>` for typed handlers. The erased runtime needs only mount serialization, action dispatch, dirty-field output, and invalidation. Do not downcast application data in a host.

Keep JSON for the first bridge implementation. Remove nested JSON strings where the receiver already expects a structured value. Do not serialize a patch, decode it in Swift, and construct the same A2UI envelope again. Adapt only what the upstream SDK requires. Measure bridge bytes and time before considering binary transport.

**Exit:** Instrument a large field with a serialization counter. A status change must leave that counter at zero after mount. Two writes to one field produce one final patch. A model field rename breaks the old Rust assignment at compile time and the old screen binding at `ttm check`.

## 6 Developer guides

**Problem.** The draft guides describe APIs that differ from the build. Treat them as inspiration until a working v0.9 library exists. Then rewrite them against the actual API. Keep migration notes and runnable sample commands with each implementation change.

## 8 Android and additional hosts

**Problem.** The AndroidX `1.0.0-alpha03` renderer does not accept the pinned A2UI 1.0 input. An upstream dependency reduces toolkit work but makes protocol compatibility a release dependency.

Retest the unchanged intake fixture when a compatible candidate appears. Check parsing, rendering, binding, action payload, in-place updates, focus, and TalkBack separately. Do not translate the protocol or count a Flutter experiment as native Compose support. Do not schedule against an assumed upstream release date.

For WinUI 3, GTK, and macOS, reuse the session fixtures before implementing a full shell. Share Swift session and catalog code where the macOS SDK permits it. Keep UI dispatcher, storage, navigation, lifecycle, and accessibility integration platform-specific. A new renderer can require substantial platform work. It must not require another session implementation.

## Implementation order

| Change | Exit condition before the next change |
|---|---|
| 1. Capture existing behavior and build timings | Generated form, approvals, portfolio, and upstream intake fixtures run independently. Record skipped target checks. |
| 2. Split generated files and migrate the form (3.2–3.3) | One generated application path on Web and iOS. Preserve the current session contract temporarily. |
| 3. Prove typed state on the form, then both samples (4.1–4.3, 5.2) | No raw controller patches, English control flags, or session data in thread-local cells. |
| 4. Change the bridge once (3.1, 4.4, 4.5) | Agree on fixtures first. Land Rust, Web, Swift, headers, and tests together. Test the agreed release boundary and the HTTP size and lifecycle trial. |
| 5. Move control rules into packages (4.6) | External control works in both generated apps without host edits. |

Stop here. Server integration, the release benchmark, and guide cleanup are not refactor deliverables.

For each change, run `cargo test --workspace --locked` at the repository root. Run `npm --prefix hosts/web test` there too. In each standalone sample, run `ttm check` before `cargo test --locked`. Run the generated starter, approval, and portfolio browser suites separately. On macOS, follow [the iOS test instructions](../hosts/ios/README.md). A missing device or toolchain leaves that target open. Do not substitute a schema pass for runtime evidence.

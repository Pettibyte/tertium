# Windows target plan

**Status:** In progress on branch `winui3`. One machine, one target. The Windows work consumes the existing WinUI 3 A2UI renderer from the OpenClaw checkout as-is. It does not extract, vendor, or upgrade that renderer.

**Environment:** All Windows work runs on the Windows host, which has `rustup` and the .NET SDK (rustc 1.100.1, .NET SDK 10.0.405 as of this writing). The devcontainer is not available for this work and no phase depends on it.

## Goal

Add a Windows target: a WinUI 3 host app renders a Tertium app's A2UI 1.0 messages with native WinUI controls, and a Rust session built for `x86_64-pc-windows-msvc` owns pages, validation, and actions. The first pass needs only this one target on this one machine. The end state is the [Weather sample](../samples/weather/) running on Windows.

## Non-goals

- No new renderer code in the first pass. The OpenClaw renderer is consumed through a local project reference because there is no NuGet package.
- No packaging, ARM64, Windows CI, or accessibility certification.
- No conformance campaign beyond the shared fixtures and the Weather journey.

## Decisions

- **Consume the renderer in place.** The host app takes a `ProjectReference` to `../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/A2UI.WinUI.csproj` in a sibling checkout. Record the renderer checkout's commit in `specs/windows-status.md` the way the schema pin is recorded. The coupling is the point of the experiment: if the renderer misbehaves, that is a renderer decision, not a host bug.
- **Use the v1.0 lane.** The Rust session codec emits pinned A2UI 1.0 messages, the same codec Web and Swift use. The renderer defaults to v0.8, so the host must call `EnableVersionOne` before the first `Push`. The v1.0 opt-in is a preview in the renderer (18 Basic controls, 14 functions); treat that as a recorded risk, not a blocker.
- **Compiler target support is a library slice first.** `ttm` accepts `"windows"` in `targets` with no manifest identity key, because the first pass is one unpackaged app on one machine. The `ttm build windows` generator arrives with the Weather phase, not before.
- **C ABI bridge, x64 native.** Mirror the [iOS bridge](../hosts/bridge/tertium_ios.h): one opaque session handle, one deferred wake callback, UTF-8 JSON in and out, owner-thread-only dispatch. A new crate `hosts/windows/bridge` builds a `cdylib` for `x86_64-pc-windows-msvc` and reuses `tertium_bridge::into_handle` instead of duplicating the open path.
- **One router per window, one session per app.** The renderer's session lifetime rules apply unchanged: create the router on the UI thread, mount and detach roots by surface ID, dispose on window close, never feed stale messages to a recycled router.
- **Evidence lives in `specs/windows-status.md`.** A pass here does not establish signed-distribution, ARM64, or accessibility support.

## Renderer consumption

The host targets `net10.0-windows10.0.22621.0`, unpackaged, x64, with Windows App SDK 2.7.0 and the .NET SDK pinned the same way as the renderer (`10.0.400`, `rollForward: latestFeature`; the host runs 10.0.405). The renderer's `Directory.Build.props` applies only inside its own tree, so the host project declares its own `WindowsAppSDKVersion` and mirrors the renderer `Sample` project's unpackaged settings. `XamlControlsResources` stays in `App.xaml`.

The host API surface, from the renderer's [getting started](../../openclaw-windows-node/docs/a2ui/v1.0/getting-started.md) and README:

| Concern | Renderer API | Host rule |
| --- | --- | --- |
| Creation | `A2UIRouter.Create(DispatcherQueue)` | UI thread only; diagnostics callback optional and must not throw |
| v1.0 opt-in | `EnableVersionOne(new VersionOneHost { Peer, AllowDisclosure })` | Before the first `Push`; omitting it renders v0.8 only |
| Mount | `VersionOneCreated` gives `view.SurfaceId` and `view.Root` | Track roots in a dictionary keyed by surface ID |
| Unmount | `SurfaceDeleted` | Remove the root; dispose the router on window close |
| Input | `router.Push(jsonl)` | Thread-safe; one JSON object per line |
| Output | `IVersionOnePeer.TrySend` | The in-process Rust session is the peer; see threading below |

Disclosure policy for the first pass: `AllowDisclosure` accepts action-event envelopes only, and `AllowModelSync` stays off. The peer is local and in-process, so there is no remote transport to protect, but the session still verifies page, surface, and action source itself. The renderer's defaults (remote media blocked, 64-surface limit, strict validation) stand unchanged.

## Architecture

| Part | Responsibility | Location |
| --- | --- | --- |
| Host verification | Workspace builds and `ttm check` on the Windows host | Phase 0 evidence |
| Renderer probe | Mounts the shared wire fixtures in a WinUI window with no Rust session | `samples/windows-probe` |
| Windows bridge | `tertium_windows_*` C ABI over `TertiumAppSession`; x64 `cdylib` | `hosts/windows/bridge` |
| Windows host | WinUI 3 app: router, session wiring, action dispatch, batch push, host requests | `hosts/windows/Host` |
| Probe session app | One hand-wired page mirroring the validation-form fixture | `samples/windows-probe/session` |
| Windows generator | `ttm build windows` output for generated apps | `crates/tertium-compiler` |
| Evidence | Environment, results, open checks | `specs/windows-status.md` |

The bridge ABI mirrors `tertium_ios.h` with Windows names:

```c
/* Matched-build ABI. Only the owner thread calls these functions. */
typedef struct TertiumWindowsSession TertiumWindowsSession;
typedef void (*TertiumWindowsWake)(uint64_t registration);
TertiumWindowsSession *tertium_windows_open(uint64_t registration, TertiumWindowsWake wake, uint32_t *session_id);
char *tertium_windows_dispatch(TertiumWindowsSession *session, const char *event);
void tertium_windows_close(TertiumWindowsSession *session);
void tertium_windows_free(char *response);
```

Threading follows the iOS rules exactly. The wake callback may fire from any worker thread, possibly after close, and must never dispatch inline; the C# host posts the registration number to the UI dispatcher and resolves it there, like `NativeSession.swift`. `dispatch` runs only on the owner (UI) thread and returns one batch string or null. `close` consumes the handle; `free` consumes one response. Keystrokes, focus, and scroll stay local; only action envelopes cross the boundary.

The action loop is: renderer peer `TrySend(envelope)` → marshal to the UI thread → `tertium_windows_dispatch(session, event)` → batch string → convert to JSONL lines → `router.Push`. The batch-shape match between the session codec and the renderer's per-line JSONL expectation is the main integration unknown; the probe and the Web host's message handling settle it before the session phases build on it.

## Phase dependencies

Phase 0 gates everything: the workspace must build and `ttm check` must work on this host before any app exists. Phase 1 gates the session phases: if the renderer does not mount the fixtures, the experiment stops. Phases 2, 3, and 4 are sequential; Phase 5 (Weather) needs 3 and 4. Everything below is `[host]`: it runs on the Windows host machine.

## Phase 0 — Host verification and compiler target support `[host]`

Goal: prove the Rust workspace builds natively on this machine and `ttm` accepts the Windows target, before any app exists.

- [x] Build every `tertium` and `tertium-*` crate on the Windows host: `cargo build -p tertium -p tertium-compiler -p tertium-controls -p tertium-macros -p tertium-control-macros -p rating-controls -p tertium-session` finishes clean.
- [x] Add `"windows"` to the target whitelist in `crates/tertium-compiler/src/project.rs`. No manifest identity key: the first pass is one unpackaged app, so discovery only accepts the target. Test `accepts_windows_target` covers it.
- [x] Fix the matched-build check in `crates/tertium-compiler/src/generate/release.rs`: cargo reports manifest paths without the `\\?\` prefix on Windows, so the plain-path vs verbatim-path comparison rejected every local build. Both sides now canonicalize before comparing. The starter contract tests pass on the host.
- [x] Run the workspace tests on the host. Known pre-existing failures, recorded not fixed: four `discovery` tests create filenames that are illegal on Windows (`rejects_invalid_segments`, `rejects_colliding_rust_types_and_reports_both_sources`, `rejects_equivalent_routes_and_reports_both_files`, `rejects_duplicate_unknown_and_invalid_control_mappings`). They fail identically on `main` and are not Windows-target blockers.
- [x] Record the environment (OS build, rustc, cargo, dotnet, renderer checkout commit) and these results in `specs/windows-status.md`.

Exit criterion (met for the build and compiler items): the workspace builds and `ttm check` runs on this host with a `windows` target selected.

## Phase 1 — Renderer probe `[host]`

Goal: prove the project-reference path and the v1.0 opt-in render the shared fixtures, before any Rust code exists. Mirror `samples/macos-probe`, but without a headless mode: WinUI needs an interactive desktop session.

- [x] Scaffold `samples/windows-probe`: a minimal unpackaged WinUI 3 app with a `ProjectReference` to the OpenClaw renderer and a `StackPanel` mount point. Record the renderer checkout commit.
- [x] Enable v1.0 with a permissive local peer and no disclosure beyond rendering; mount and unmount surfaces on create/delete events.
- [x] Load `tests/session/fixtures/surface.json` and verify the form renders with the Basic Catalog controls.
- [x] Verify `@path` binding: typing updates the bound value in the same control without losing focus.
- [x] Verify the submit action emits an envelope whose context matches `action.json` (resolution and emission, driven the way the button does or by a real click).
- [x] Apply `validation-update.json` and verify `/status` writes to the same surface and the same field instance.
- [x] Write results, screenshots if practical, and open checks into `specs/windows-status.md`.

Exit criterion: the fixtures render, bind, emit, and patch in a real window on the host machine. A failure here stops the plan and reopens the renderer decision.

## Phase 2 — Windows ABI bridge `[host]`

Goal: a matched-build Rust cdylib with the same lifetime rules as the iOS bridge.

- [x] Add `hosts/windows/bridge` to the workspace: crate `tertium-windows-bridge`, `crate-type = ["cdylib", "rlib"]`, depending on `tertium-bridge` (reuse `into_handle`) and `tertium-session`.
- [x] Write `hosts/windows/bridge/tertium_windows.h` as above and implement the four exported symbols. A failed diagnostic must not panic across the boundary.
- [x] `rustup target add x86_64-pc-windows-msvc` if not present; build `--release --target x86_64-pc-windows-msvc`.
- [x] Unit tests for the session-handle lifecycle in Rust (open, dispatch rejection, close, free), runnable with `cargo test` on the host.
- [x] FFI smoke test on the host: load the DLL, open a session, dispatch one event, free the response, close.

Exit criterion: the DLL builds for x64 on the host, and the lifecycle test passes against the real DLL.

## Phase 3 — Session-wired host `[host]`

Goal: one Tertium app runs end to end on Windows: UI actions reach Rust, Rust batches reach the screen.

- [x] Create the probe session app: a `ttm new` starter project with one page mirroring the validation-form fixture (a `TextField` bound to `/reference`, a `Button` submit action, a `/status` string). Run `ttm check` on the host to generate page wiring. This is hand-wired app code, not a generator output; record the drift risk in the status doc.
- [x] Wrap that app as a cdylib exposing an `open` closure for `into_handle`.
- [x] Add `hosts/windows/Host`: the WinUI 3 app that owns the router, loads the DLL via P/Invoke with `x64` platform target, and implements the peer-to-session-to-push loop above. Marshal wake callbacks to the UI dispatcher; never dispatch inline.
- [x] Verify the full loop: type `AB`, submit, and the action reaches Rust; `AB` yields the error fixture's `/status` value; `ABC` succeeds; the same field instance keeps draft and caret across the patch.
- [x] Verify a restart path: closing the window disposes the router and session; reopening does not reuse stale messages.

Exit criterion: the validation-form behavior matches the fixture on Windows, apart from timestamps.

## Phase 4 — Tertium control extensions `[host]`

Goal: the Tertium control library works on Windows, so generated apps using it do not silently lose controls. The renderer documents internal extension seams: a control is a `ComponentFactory` with validation, ordered child references, and per-occurrence view creation, tested through the renderer's card harness before production registration.

- [x] Inventory the extension surface: `VisibilityContainer`, `DataGrid`, and `Sheet` from `crates/tertium-controls` (FlexBox stays planned and out of scope). For each, decide whether a WinUI adapter is needed or an existing Basic control covers the behavior. Outcome: all three are Tertium-catalog components with no Basic equivalent, so each needs its own WinUI adapter.
- [x] Implement the WinUI adapters at the renderer's reserved paths (`Rendering/Renderers/Name.cs` with its test pair), one control at a time, each passing its own card test before the next starts. `VisibilityContainer` hides its child without changing the surface or clearing data, exactly as the [web control](../hosts/web/src/react/visibility.tsx) does; `DataGrid` keeps stable row IDs and the same `row_id` action payload; `Sheet` maps the side-sheet behavior to a WinUI flyout or overlay with focus return.
- [x] Keep the adapters inside the renderer checkout on the same branch discipline as the rest of the coupling: record every renderer-side change and commit in `specs/windows-status.md`, because the extraction work must absorb them later.
- [x] Add the `windows` entry to `crates/tertium-compiler/support/renderers.json` with the renderer version and the catalogs it verifies (Basic Catalog plus the Tertium control catalog), `verified` only once the card tests and the screens below pass.
- [x] Verify through a real window: visibility toggling moves focus like the web control, grid row actions resolve distinct payloads, sheet opens and returns focus.

Exit criterion: every Tertium control used by the Weather sample renders and acts correctly on Windows, and the manifest entry is published.

## Phase 5 — Weather sample on Windows `[host]` (final)

Goal: the [Weather sample](../samples/weather/) builds, runs, and behaves on Windows like it does on web, iOS, and macOS.

- [ ] Add `"windows"` to `samples/weather/tertium.json` targets.
- [ ] Build the `ttm build windows` generator: emit an unpackaged WinUI 3 project (csproj, `App.xaml` with `XamlControlsResources`, window shell) from the checked app, mirroring what the iOS and macOS generators emit. Wire the generated session factory through the Phase 2 bridge; the generated app exports `tertium_windows_open` the way the Apple targets export `tertium_ios_open`.
- [ ] Implement the host request surface the sample needs: typed storage `get`/`set`/`remove` and outbound HTTP for the NWS API, replacing the Web `localStorage` and fetch adapters with a Windows implementation behind the same session request boundary.
- [ ] Add the `languageTag` batch handling so label rebuilds work without a second locale.
- [ ] Run the Weather journey on Windows: add and remove saved locations, language change rebuilds labels without a weather request, theme applies, offline NWS fixtures still drive the states, storage restores across sessions. Record manual screen-reader checks as open, as the other status docs do.
- [ ] Update the [README](../README.md) status to note Windows support and link this plan. Do not claim parity with the supported targets.

Exit criterion: the Weather sample runs on Windows with routing, storage, localization, and the NWS flow working against the fixtures, and its journey checks recorded in `specs/windows-status.md`.

## Risks

- **Preview protocol.** The renderer's v1.0 support is a labeled preview. Behavior can change under the project reference; the recorded commit is the baseline.
- **External coupling.** The build depends on a sibling checkout at a sibling path. A missing or moved checkout must fail with a clear MSBuild error; the probe README states the expected layout. Phase 4 changes inside the renderer checkout must be recorded so extraction can absorb them.
- **Hand-wired session app.** Phase 3's app is not compiler-generated output and can drift from what `ttm` would produce. The generator lands in Phase 5, not before.
- **Batch shape.** The session codec's batch must map cleanly onto the renderer's one-JSON-object-per-line `Push`. If it does not, the host converts, but the conversion is host code the other targets do not need; flag it in the status doc rather than hiding it.
- **Interactive desktop only.** Every verification needs a signed-in desktop session. A locked or absent desktop is an infrastructure error, not a skip.
- **Windows-illegal test fixtures.** The four pre-existing discovery test failures show some tests assume POSIX filenames. Later phases avoid creating such fixtures on this host.

## Sources

- [Renderer getting started](../../openclaw-windows-node/docs/a2ui/v1.0/getting-started.md), [architecture](../../openclaw-windows-node/docs/a2ui/v1.0/architecture.md), and the renderer README in the OpenClaw checkout
- [iOS ABI](../hosts/bridge/tertium_ios.h) and [bridge implementation](../hosts/bridge/src/lib.rs)
- [macOS app target plan](macos-app-target.md) and [macOS status](macos-status.md) for phase and evidence structure
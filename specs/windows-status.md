# Windows status

## V2 host-owned catalogs

The [v2 plan](windows-target-v2.md) runs on Windows x64 with .NET SDK 10.0.405 and Windows App SDK 2.7.0. The source build uses two sibling checkouts:

- `openclaw-windows-node` at `d7750c31f6faa0784c9bf0716397213a931fb130`. Both the probe and generated host use a `ProjectReference` to `src/OpenClaw.Tray.WinUI/A2UI/A2UI.WinUI.csproj`.
- `json-everything` at `13fe1f8f63cfc878650efa0c6951c5b74b438d93`. The renderer’s `JsonEverything.targets` restricts the source build to .NET 10. The consuming project needs a local `Directory.Build.rsp` for restore and build. Without it, restore fails with NETSDK1045 on .NET 11.

Neither dependency needed source changes. OpenClaw retained its pre-existing untracked `nul` entry. Neither checkout had a tracked diff after the runs. The experimental build at `41d19a09` is obsolete.

### Results and reproduction

- From the repository root, `cargo test --no-fail-fast -p tertium-compiler -p tertium-controls -p tertium-windows-bridge -p tertium-session` passed 74 tests. Coverage includes catalog generation, missing sources, independent packages, action names, and Rust routing.
- From `hosts/web`, `npm ci --ignore-scripts` and `npm test` passed the TypeScript build and six request tests. These are not browser control tests.
- The [Basic probe](../samples/windows-probe/README.md) passed in a real window. UI Automation set the field to AB. The action matched the fixture, the status changed in place, and deletion unmounted the form. The development host with the Rust session rejected AB and accepted ABC.
- From `hosts/windows/HostQueueTests`, `dotnet run -c Release` passed the dispatcher tests. The production peer rejects a stopped queue and drops actions for retired pages. The test shares `tests/session/windows-actions.json` with the Rust session tests.
- After `cargo build -p tertium-compiler --bin ttm`, use the resulting executable for `ttm build windows` in `samples/windows-probe/session` and `samples/weather`. Both generated hosts built with zero warnings and errors. The [Tertium probe](../samples/windows-probe/README.md#run-the-tertium-scenario) used the generated registry. It passed focus evacuation, distinct row payloads (`r1`, `r2`), empty dismissal context, and focus return.
- A temporary generated app combined Basic, Tertium, and an independent Badge catalog. Badge displayed Rust responses to Open and Pin for alpha and beta across row reversals. An initially hidden field retained its draft after hide and show. The controller vetoed the first dismissal and accepted the second. A disabled dismiss button stayed disabled. A controller-driven close did not echo a dismissal. This extra fixture was not added to the repository.
- From the root, `powershell -NoProfile -STA -File samples/weather/verify-journey.ps1 -NoScreenshots` reported `JOURNEY=PASS`. The offline run covered adding and removing Denver, Seattle observations and forecasts, no coverage, navigation, Spanish labels, theme, and persistence across restarts. The script uses a new temporary store and stops only its own processes.

Open: run Apple regression tests on macOS. Physical keyboard, caret, and screen-reader behavior remain manual checks. This run used UI Automation without new screenshots. It does not establish ARM64 or packaged distribution support.

## Historical results before v2

The remaining entries describe the original experiment. They are not current dependency instructions or evidence for the v2 revision.

## Test environment

- Windows host `Travis-Omnibook`, build 26300 (MINGW64 shell), x64.
- rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1.
- .NET SDK 10.0.405.
- Tertium checkout: branch `winui3` at `057d6b210f7f1e961d5141fa5600e62035db3407`; the Phase 0 compiler fixes and the Phase 1 probe were committed on top of it on the same branch.
- Renderer checkout: `../openclaw-windows-node`, branch `a2ui-1.0` at `f26b43afa7af53874799289198ab8d99453a27a4`. This is the baseline the project reference couples to; record every later renderer-side change here. The Phase 1 probe build consumed this commit unchanged.
- The devcontainer is not available for this work; every check below runs on the host.

## Phase 0 — Host verification and compiler target support

Status: build and compiler items passed on 2026-12-19 on the host.

`cargo build -p tertium -p tertium-compiler -p tertium-controls -p tertium-macros -p tertium-control-macros -p rating-controls -p tertium-session` finished clean on the host (42s dev profile).

Compiler changes on branch `winui3`:

- `crates/tertium-compiler/src/project.rs`: `"windows"` added to the target whitelist. No manifest identity key; the first pass is one unpackaged app.
- `crates/tertium-compiler/src/generate/release.rs`: the matched-build check canonicalizes both sides of the manifest-path comparison. Cargo reports paths without the `\\?\` prefix on Windows, which previously made every local build read as a second checkout.
- Test `accepts_windows_target` added to `crates/tertium-compiler/tests/discovery.rs`; it passes.

Test results on the host:

- `cargo test -p tertium-compiler --test starter`: 2 passed. These failed on `main` before the release-path fix, confirming the fix unblocks `ttm check` on this host.
- `cargo test -p tertium -p tertium-session -p tertium-controls`: all passed.
- `cargo test -p tertium-compiler --test discovery`: 9 passed, 4 failed. The 4 failures (`rejects_invalid_segments`, `rejects_colliding_rust_types_and_reports_both_sources`, `rejects_equivalent_routes_and_reports_both_files`, `rejects_duplicate_unknown_and_invalid_control_mappings`) fail identically on `main`: they create filenames that are illegal on Windows. Pre-existing, recorded, not fixed.

Open checks:

- [x] `specs/windows-status.md` environment block finalized once the renderer commit is first consumed by a build (Phase 1): the probe build consumed `f26b43af` unchanged.
- [x] `ttm check` end to end on a scratch app with `"targets": ["windows"]` (rides with Phase 3's probe session app).

## Phase 1 — Renderer probe

Status: passed on 2026-12-19 on the host. `samples/windows-probe` builds against the renderer checkout through a `ProjectReference` and renders the shared fixtures in a real window.

Build and run:

- `dotnet build -c Release` from `samples/windows-probe` succeeds with the renderer consumed in place (no extraction, no vendoring). The project mirrors the renderer `Sample`'s unpackaged settings: `net10.0-windows10.0.22621.0`, `WindowsPackageType=None`, self-contained x64, Windows App SDK 2.7.0, `XamlControlsResources` in `App.xaml`.
- The probe has no headless mode; verification drove the real window with UI Automation (`samples/windows-probe/verify-uia.ps1`): real keystrokes into the field, `InvokePattern` on the submit button, verdict and status text read back from the tree.

Results (all on the host, interactive desktop session):

- The fixture form renders with Basic Catalog controls: labeled `TextField`, `Button` with a `Text` child, status `Text`.
- Typing `AB` updates the bound value in the same control and keyboard focus is kept.
- Submitting emits an envelope whose surface, source, name and context match `action.json` apart from the timestamp; the probe compares and reports PASS.
- Applying `validation-update.json` writes `/status` to the same surface and the same field instance: the bound status text changes in place.
- `deleteSurface` unmounts the root; the form disappears from the window.
- Screenshots: `specs/windows-screenshots/probe-form.png` (PASS state) and `probe-deleted.png` (unmounted).

Renderer findings recorded for later phases (renderer behavior, not host bugs):

- The v1.0 data model is internal (`SurfaceData`); the public host API cannot read it. The probe verifies the patch through the rendered status text, identified by the fixture's `@accessibility` `live: polite` mapping to `AutomationProperties.LiveSetting`. Phase 3's host must not assume a public model read either.
- The legacy `DataModelStore.GetOrCreate` throws for a surface ID reserved by a v1.0 `createSurface`. A first probe draft called it and the unhandled throw crashed the WinUI message pump (`CoreMessagingXP.dll`, `0xc000027b`). The shipped probe never touches the legacy store for v1.0 surfaces.
- `Push` from the UI thread applies messages inline, so a host can observe the result immediately after `Push` returns; off-thread `Push` still parses on the calling thread.

Open checks after Phase 1:

- Screen-reader focus behavior is not exercised; recorded as open, as the other status docs do.
- Every interactive verification needs a signed-in desktop session; a locked or absent desktop is an infrastructure error.

## Phase 2 — Windows ABI bridge

Status: passed on 2026-12-19 on the host.

- `hosts/windows/bridge` joins the workspace as `tertium-windows-bridge`, `crate-type = ["cdylib", "rlib"]`. The rlib lets matched app builds link the handle lifecycle and reuse `tertium_bridge::into_handle`; the cdylib is the standalone test binary.
- `tertium_windows.h` mirrors `tertium_ios.h` with Windows names; the four symbols are implemented in `src/lib.rs`. Diagnostics go to stderr and never panic across the boundary.
- The standalone DLL's `tertium_windows_open` uses a built-in minimal session (the validation-form shape, mirroring the bridge crate's test session). Matched app builds will export their own `open` over the generated factory, the way Apple targets export `tertium_ios_open`.
- `cargo build -p tertium-windows-bridge --release --target x86_64-pc-windows-msvc` finishes clean on the host.
- `cargo test -p tertium-windows-bridge`: 3 passed (open writes a positive session ID; dispatch rejects malformed input and batches valid input; nulls are no-ops and late wakes only post IDs).
- FFI smoke test against the real DLL (`hosts/windows/bridge/smoke.ps1`, P/Invoke from PowerShell): open returns a handle and session ID, dispatch rejects `{"rejected":true}`, free and close consume the response and the handle. All PASS.

Open checks after Phase 2: none beyond the phase list; the host-side consumer lands in Phase 3.

## Phase 3 — Session-wired host

Status: passed on 2026-12-19 on the host. One Tertium app runs end to end on Windows: UI actions reach Rust, Rust batches reach the screen.

What was built:

- `samples/windows-probe/session`: a `ttm new` starter whose single page is the validation-form fixture. `ttm check` with `"targets": ["windows"]` generates the page wiring (this also closes the Phase 0 open check for `ttm check` end to end on a windows-targeted app). The app is hand-wired, not a Phase 5 generator output; the drift risk is recorded here and the generator lands in Phase 5.
- The session crate exports `tertium_windows_open` over `tertium_windows_bridge::open_with`, and links the bridge rlib with `default-features = false` so the standalone `open` symbol never collides with the app's; the linked rlib re-exports `tertium_windows_dispatch/close/free`, so `tertium_app.dll` carries the whole matched-build ABI.
- `crates/tertium-compiler`: the generated `pages.rs` now compiles `.tertium/registry.rs` for `target_os = "windows"` as well, so the session runtime builds for the Windows target. The `windows` entry in `support/renderers.json` (verified, Basic Catalog only) landed earlier than the plan's Phase 4 slot, because `ttm check` cannot gate a windows-targeted app without it; Phase 4 still owns the Tertium control adapters and their verification.
- `hosts/windows/Host`: the WinUI 3 app. It owns the router, P/Invokes `tertium_app.dll` with an x64 platform target, and implements the loop: renderer peer envelope → owner-thread action event → `tertium_windows_dispatch` → batch messages pushed as JSONL lines. Wake callbacks post a registration number and resolve on the UI dispatcher; dispatch never runs inline. The build fails with a clear MSBuild error when the session DLL has not been built.

Host findings recorded for later phases (renderer and session behavior, not host bugs):

- The session rejects actions until the page is attached: the host dispatches `{"kind":"attached","pageInstanceId":…}` after the startup batch mounts, the way the Apple host attaches after the initial model.
- `Mount.state` serializes camelCase: the variant is `"page"`, not `"Page"`.
- The v1.0 model stays internal; the host verifies state through rendered text, as in Phase 1.
- The UIA wrapper does not expose a readable caret index; draft survival across the patch is verified through the same control instance and value, and the caret position is a manual check.

Results (all on the host, interactive desktop session, driven by `hosts/windows/Host/verify-uia.ps1`):

- Startup mounts the validation form from the Rust session; the log shows the session started and no host requests.
- Typing `AB` and submitting reaches Rust; the status renders `Enter at least three characters.` (the error fixture's value). The draft `AB` survives the patch in the same field instance.
- Replacing the draft with `ABC` and submitting renders `Code accepted.` with the draft `ABC` kept.
- Restart: closing the window ends the process; a fresh launch renders an empty status and a new session, so no stale messages are reused.
- Screenshots: `specs/windows-screenshots/host-ab.png`, `host-abc.png`, `host-restart.png`.

Open checks after Phase 3:

- Caret position and screen-reader focus behavior are manual checks, recorded as open.

## Phase 4 — Tertium control extensions

Status: passed on 2026-12-19 on the host. VisibilityContainer, DataGrid, and Sheet are implemented, their card tests pass, the real-window verification passed, and the `windows` renderer entry is published with the Tertium catalog.

Inventory outcome: all three controls are Tertium-catalog components with no Basic equivalent, so each needs its own WinUI adapter; FlexBox stays out of scope.

Renderer-side changes (recorded per the coupling rule; all on branch `a2ui-1.0` of `../openclaw-windows-node`, on top of baseline `f26b43af`):

- Commit `936447f0`:
  - `src/OpenClaw.Tray.WinUI/A2UI/Rendering/TertiumCatalog.cs` (new): the production registration seam, outside the renderer's reserved adapter paths. It embeds the Tertium wire catalog (`https://tertium.dev/catalogs/tertium/v1/catalog.json`), extracted from the Rust contract with `cargo run --bin tertium-contract` in `samples/windows-probe/session`; re-extract whenever the Rust declarations change. `Install` adds the schema and registers one factory per implemented control. The schema declares all three controls; a control without a factory resolves to `CATALOG_NOT_FOUND` until its adapter lands.
  - `Rendering/NativeCatalog.cs`: the constructor now calls `TertiumCatalog.Install(this)` before the `includeBasic` early return, so production hosts and card tests alike resolve tertium components without extra wiring. The Host assembly has no `InternalsVisibleTo`, so registration cannot live host-side.
  - `Rendering/Renderers/VisibilityContainer.cs` (new, reserved path): the adapter. The child view stays mounted; `visible` binds through the renderer's boolean coercion. Hiding collapses the container after focus has left the subtree — nearest focusable ancestor, else a `FocusManager` tab-order move — mirroring the web control's app-root focus. Showing restores layout without pulling focus back.
  - `Tests/WinUI.Tests/VisibilityContainerTests.cs` and `Tests/WinUI.Tests/Fixtures/VisibilityContainer/` (new, reserved paths): the card test. Its fixture references the subject with `@catalogId` at the Tertium catalog, so the subject resolves through the production registration path.
- Design note: the earlier baton idea of registering the subject under the Tertium catalog id after `CardHarness.Create` was superseded — the constructor hook registers the implemented factories, so re-registering would collide (`Dictionary.Add` duplicate). Card tests exercise the production path as-is instead.
- Commit `c67f471d` (leg 3):
  - `src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/DataGrid.cs` (new, reserved path): the adapter. The bound grid model renders as a native table — title, ordered columns, ordered rows, cells matched by `field_id` — and rebuilds whenever the data binding or an action label changes, keyed by `row.id`, so a surviving row keeps its identity. Each row action button dispatches `{"event":{name, context:{row_id}}}` through the mount, the same payload the web and Apple targets send. Bound action labels resolve reactively and only usable labels render buttons, as the web control does; a row action's focus returns to its replacement button after a rebuild, and focus is never stolen from a live control outside the grid.
  - `Rendering/TertiumCatalog.cs`: `Install` now registers the `DataGrid` factory alongside `VisibilityContainer`; the schema already declared it.
  - `Tests/WinUI.Tests/DataGridTests.cs` and `Tests/WinUI.Tests/Fixtures/DataGrid/` (new, reserved paths): the card test. Its fixture mirrors the compiler's grid screen check: one literal and one bound action label, two rows, nested cell writes, row removal, and deleteSurface.
- Commit `35b01738` (leg 4):
  - `src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/Sheet.cs` (new, reserved path): the adapter. The sheet is controlled: the child view stays detached while closed, and a modal `ContentDialog` hosts the bound header (title plus dismiss button) and the child only while `open` resolves true. The session owns dismissal: the dismiss button and the Escape key dispatch the named action with the empty context the web control sends, and nothing closes the sheet locally — Escape is intercepted at the dialog content root and swallowed, so the WinUI dialog's own Escape close never fires (the card test confirms the dialog stays open and is not even re-created). A real close (model `open=false`) returns focus to the element that had focus before the sheet opened, mirroring the web dialog's invoker restore; a close that arrives while `open` is still true reopens, so visibility keeps matching the model. The dismiss button is enabled only while `dismissible` resolves true, and the bound title and dismiss label update reactively. The inline host is a zero-size anchor, like the web control's null render while closed.
  - `Rendering/TertiumCatalog.cs`: `Install` now registers the `Sheet` factory alongside `VisibilityContainer` and `DataGrid`; all three declared controls now have adapters.
  - `Tests/WinUI.Tests/SheetTests.cs` and `Tests/WinUI.Tests/Fixtures/Sheet/` (new, reserved paths): the card test. Its fixture drives the Weather sheet's wire shape (bound `open`, `dismissible`, `title`, and dismiss label).

Checks on the host (interactive desktop session):

- `A2UI_CARD=VisibilityContainer dotnet run --project Tests/WinUI.Tests`: PASS — the subject mounts through the Tertium catalog; the child stays mounted while hidden; focus leaves the hidden subtree (it lands on the outer Button); the model keeps the flag; the bound child text updates while hidden; re-showing restores layout without pulling focus back; teardown is clean.
- `A2UI_CARD=DataGrid dotnet run --project Tests/WinUI.Tests`: PASS — the subject mounts through the Tertium catalog; title, headers, row labels, and cells render in model order; both action labels render per row with the web control's `"${label}: ${row}"` names; clicks on two rows dispatch envelopes whose contexts are the distinct stable payloads `{"row_id":"r1"}` and `{"row_id":"r2"}`; a nested cell write rebuilds the table, replaces the button instances, and returns focus to the replacement button; the bound label updates every row; a removed row drops its buttons; teardown is clean.
- `A2UI_CARD=Sheet dotnet run --project Tests/WinUI.Tests`: PASS — the subject mounts through the Tertium catalog; the child stays detached while closed and the inline host takes no space; opening through the model hosts the child in a modal dialog with the bound title and an enabled dismiss button; a dismiss click dispatches `{"name":"dismiss_sheet","context":{}}` from source `sheet` and the sheet stays open; Escape dispatches the same action and the sheet stays open without even being re-created (the content-root key handler stops the dialog's native Escape close); the bound title updates while open; model `open=false` closes the dialog and returns focus to the pre-open invoker; reopening with `dismissible=false` disables the dismiss button and makes Escape inert (no action, no close); deletion while open closes the dialog with a clean teardown.
- Regression after the Sheet increment: `A2UI_CARD=VisibilityContainer` and `A2UI_CARD=DataGrid` PASS, and `A2UI_CARD=Button`, `A2UI_CARD=Modal`, and `A2UI_CARD=Divider` all PASS (Button and Divider with `A2UI_TEST_IMAGES` set; without it they abort on the screenshot capture, an environment prerequisite, not a failure), and the renderer's full default suite (`dotnet run --project Tests/WinUI.Tests` without `A2UI_CARD`) exits 0 against the final code.

Real-window verification and manifest publication (leg 5):

- The probe grew a Tertium scenario: `WINDOWS_PROBE_SCENARIO=tertium` mounts the new shared fixture `tests/session/fixtures/tertium-surface.json` — one surface using all three Tertium controls through the production registration seam (the `NativeCatalog` constructor hook, the same path the Host consumes) — and plays the session role, turning each action envelope into the model update a real session would answer with. `TertiumScenario.cs` holds the scenario; `samples/windows-probe/verify-tertium.ps1` drives the window through UI Automation.
- The session-stack route was considered and rejected for this phase: the control contract's `#[control]` declarations carry no `windows` implementation entries (the macro accepts only web/ios/macos), so a windows-targeted session app cannot pass `ttm check` with Tertium catalog components until the Phase 5 compiler work lands. The probe verifies the adapters through the production registration path without pulling that work forward; the Phase 5 Weather journey remains the full-stack confirmation.
- Results (all on the host, interactive desktop session, driven by `verify-tertium.ps1`):
  - Visibility: focus starts on the inner button inside the container; the hide collapses the container and focus leaves the hidden subtree, landing on a visible Button outside it — the web control's app-root focus mapped to the adapter's evacuation. PASS.
  - Grid: the two rows' action buttons dispatch envelopes whose contexts are the distinct stable payloads `{"row_id":"r1"}` and `{"row_id":"r2"}`, with the grid as the action source. PASS.
  - Sheet: the opener takes focus, the sheet opens as a modal dialog hosting the bound title and dismiss button, the dismiss dispatches `{"name":"dismiss_sheet","context":{}}` from source `sheet`, the model close returns focus to the pre-open invoker (`Button 'Open sheet'` both before and after). PASS.
  - The assembled verdict reads `PASS: tertium visibility focus, grid row payloads, and sheet focus return`. Screenshots: `specs/windows-screenshots/probe-tertium-sheet.png` (sheet open) and `probe-tertium-pass.png` (final state).
- Form-scenario regression after the scenario switch: the default flow was re-driven programmatically (mount, bound value set and read back, submit, the `action.json` match verdict, the in-place `/status` patch, and the delete unmount all PASS). The physical keystroke step could not be re-run: the workstation was locked during this leg (`LogonUI` present, `SendKeys` access denied — an infrastructure error, not a skip). The Phase 1/3 evidence covers the keystroke path and the scenario-switch diff does not touch it; a plain re-run of `verify-uia.ps1` closes this once the desktop is unlocked.
- The `windows` entry in `crates/tertium-compiler/support/renderers.json` now lists both catalogs — the Basic catalog and `https://tertium.dev/catalogs/tertium/v1/catalog.json` — still `verified: true`, with the version suffix moved to the consumed renderer commit `35b01738`. `ttm check` on the probe session app passes with the entry, and `cargo test -p tertium-compiler` shows no new failures (the four pre-existing discovery failures are unchanged).
- Note: the compiler's package-catalog gate (`check_support`) still requires a `windows` implementation entry per control before a windows-targeted app can check Tertium catalog screens; the manifest entry advertises what the renderer verifies, it does not open that gate. Phase 5 owns it.

Open checks after Phase 4:

- The form scenario's physical keystroke re-run (`verify-uia.ps1`) waits on an unlocked desktop; everything else in the flow passed programmatically this leg.
- The web sheet dismisses on a backdrop click when dismissible; the WinUI overlay has no backdrop-click target (the dialog scrim does not receive clicks), so dismissal is the dismiss button and Escape only. Recorded as a platform mapping, not a gap to fix in the first pass.
- Screen-reader focus behavior is not exercised; recorded as open, as the other status docs do.

Checks still open by later phases: everything in Phase 5 of the plan, minus what the Phase 5 section below records as closed.

## Phase 5 — Weather sample on Windows

Status: complete on the host. Increment 1 (leg 6) opens the control contract's package gate; increment 2 (leg 7) lands the `ttm build windows` generator; increment 3 (leg 8) lands the host request surface and batch presentation; increment 4 (leg 9) runs the Weather journey against the offline fixtures and updates the README; the fresh-context final review passed in leg 10 (recorded below).

Increment 1 — the control contract carries the Windows target:

- The `#[control]` macro accepts a `windows` target key, and all three Tertium controls (`VisibilityContainer`, `DataGrid`, `Sheet`) declare their WinUI adapter pointers into the sibling renderer checkout: `../../../openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/Rendering/Renderers/<Name>.cs` (package-relative from `crates/tertium-controls`).
- Design decision — the in-place renderer. The WinUI renderer is consumed from the sibling checkout by project reference, so its sources are not a build input for this workspace. The `windows` entry in `crates/tertium-compiler/support/renderers.json` carries `"in_place": true`, and `resolve_component` records the package-joined pointer without requiring the file to exist locally. Leg 5 rejected baking the sibling path in as build-time coupling for every target's build; this keeps that rejection: the pointer is recorded for extraction and documentation, but a machine without the sibling checkout can still check and build every other target, and a windows build fails at the MSBuild project reference with a clear error, as the plan's risk section expects. The portable contract crate cannot break on machines without the sibling (the devcontainer), because the contract helper embeds the Tertium catalog unconditionally for every app.
- Alternatives considered and rejected: requiring the sibling file at registration (breaks `ttm check` for every app on machines without the sibling); making the existence check target-aware for all targets (a broader behavior change that would also weaken ios/macos declaration hygiene for unselected targets); recording a renderer-relative path with the sibling root in `renderers.json` (splits the coupling knowledge across two files for no gain).
- `samples/weather/tertium.json` now targets `["web", "ios", "macos", "windows"]`; the plan's first Phase 5 checkbox is ticked. Weather uses `VisibilityContainer` and `Sheet` on its screens; `DataGrid` is catalog-declared but unused by Weather, and its windows entry keeps the catalog complete.
- The wire catalog is unchanged: implementations are private metadata, and a before/after diff of `cargo run --bin tertium-contract` in `samples/windows-probe/session` shows the `catalog` document byte-identical with only the three private `windows` pointers added. `TertiumCatalog.cs` needs no re-extraction; the renderer checkout is untouched, still at `35b01738`.

Checks (host, interactive desktop session):

- `cargo test -p tertium-controls`: catalog tests pass, including the new pin that every control's windows pointer points into the sibling renderer checkout.
- `cargo test -p tertium-compiler --no-fail-fast`: discovery 10 passed / 4 failed — the same four pre-existing Windows-illegal-filename failures recorded in Phase 0, unchanged; the new `accepts_an_in_place_renderer_without_local_sources` passes. screens 19 passed, starter 2 passed, walker 4 passed, ttm unit 9 passed. No new failures.
- `ttm check` in `samples/weather` with the windows target: `Checked 3 screen(s)`. `ttm check` in `samples/windows-probe/session`: `Checked 1 screen(s)`.
- `cargo check --workspace`: clean. Run under a separate target directory because two `rust-analyzer-proc-macro-srv` processes held a stale build-artifact lock (`LNK1104`) — environmental, not a code issue; the user's processes were left alone.

Open items for the remaining Phase 5 work: the `ttm build windows` generator, the host request surface (typed storage and outbound HTTP for NWS), `languageTag` batch handling, the Weather journey on Windows, and the README status update. The Phase 4 open checks above stay open.

Increment 2 — the `ttm build windows` generator (leg 7):

- The registry now exports the Windows open symbol. `crates/tertium-compiler/src/generate.rs` emits `tertium_windows_open` for any app whose targets include `windows`, gated on `target_os = "windows"`, calling `tertium_windows_bridge::open_with(__tertium_open_compiled_session, …)` — the exact analogue of the Apple targets' `tertium_ios_open` over `into_handle`. The generated app therefore carries the whole matched-build ABI the host P/Invokes, with no hand-written export.
- The probe session's hand-wired `mod windows` (the Phase 3 stopgap that recorded the drift risk) is removed; the generated registry now emits the same symbol, so the drift risk it stood for is closed. Its `host_loop_tests` drive `__tertium_open_compiled_session` directly and are unaffected.
- New generator `crates/tertium-compiler/src/generate/windows.rs`. `build` gates on an index page at `/` and a Windows host, then `emit` writes `.tertium/hosts/windows/`: the shared shell (`App.xaml`, `App.xaml.cs`, `MainWindow.xaml`, `MainWindow.xaml.cs`, `NativeSession.cs`, `app.manifest`, `global.json`) copied verbatim from `hosts/windows/Host`, and a rendered `TertiumApp.csproj`. `build` then builds the app's own session DLL (`cargo build --locked --lib --release --target x86_64-pc-windows-msvc`), builds the host (`dotnet build -c Release`), and publishes the runnable app to `dist/windows/`.
- Design decision — the project file is the only rendered part. The WinUI shell is app-independent (it P/Invokes `tertium_app.dll` and pushes session batches), so it is copied verbatim like the Apple generators copy `hosts/apple/Sources`. Only the csproj varies: the session DLL is referenced relatively (`$(MSBuildThisFileDirectory)..\..\..\target\x86_64-pc-windows-msvc\release\tertium_app.dll`), and the renderer is a `ProjectReference` to the sibling checkout baked as an absolute path. The baked path has the `\\?\` verbatim prefix stripped, because MSBuild cannot import a project through one (`MSB4019`, the `?` URL-encodes to `%3f`); a missing or moved sibling still fails the build at the project reference, as the plan's risk section expects.
- Design decision — fixed `TertiumApp` naming. The generated project is `TertiumApp.csproj` → `TertiumApp.exe` under `dist/windows/`, mirroring the Apple targets' fixed `TertiumApp.xcodeproj` / `TertiumApp.app` scheme; the window shell keeps its generic `WindowsHost` namespace and title. The session crate is always `tertium-app` → `tertium_app.dll`, so the host's `DllImport("tertium_app.dll")` needs no per-app wiring.
- The starter template (`templates/starter/Cargo.toml.j2`) now carries `tertium-windows-bridge` under `cfg(windows)` with `default-features = false`, and `starter()` passes the `windows_bridge` path. `samples/weather/Cargo.toml` gains the same dependency. The matched-build check in `generate/release.rs` now requires `tertium-windows-bridge` from this checkout whenever `windows` is a target.
- The CLI gains `build windows` (`crates/tertium-compiler/src/main.rs`): it verifies `windows` is a selected target, then calls `generate::build_windows`. The usage string lists it.
- Tests: `emit_writes_the_shell_and_project` (windows.rs) pins the emitted shell and the rendered csproj (session-DLL path, renderer reference, no leftover placeholder). `windows_starter_registry_exports_the_open_symbol` (starter.rs) checks a windows-targeted starter and asserts the registry exports `tertium_windows_open` over `open_with` and not `tertium_ios_open`, with no host project generated at check time.
- Test-suite note: the iOS foreign-bridge test had to drop the starter's `tertium-windows-bridge` line before swapping in the foreign `tertium-bridge`. With the Windows bridge present, the real `tertium-bridge` it pulls in collides with the foreign one in the lockfile, and cargo reports the collision instead of the mixed-build diagnostic under test. Dropping the line isolates the diagnostic; the comment in the test records why.

Checks (host, interactive desktop session):

- `ttm build windows` in `samples/windows-probe/session` runs end-to-end: the session DLL builds, the sibling renderer restores and builds (`A2UI.WinUI.dll`), the host builds (`TertiumApp.dll`), and `dist/windows/` is published (338 files, self-contained `TertiumApp.exe`).
- The published app launches and stays alive (process liveness over a six-second window); a missing or broken `tertium_windows_open` export would fail the host's P/Invoke at startup. The generated registry's export is confirmed present in the DLL alongside the bridge's re-exported lifecycle symbols (`tertium_windows_dispatch/close/free`); the `tertium_ios_*` symbols in the export table predate this leg (the unconditional `no_mangle` exports of `tertium-bridge`, which the Windows bridge has linked since Phase 3) and are inert for the host.
- `ttm check` in `samples/weather` with the windows target: `Checked 3 screen(s)`, and the registry exports `tertium_windows_open`.
- `cargo test -p tertium-compiler --no-fail-fast`: discovery 10 passed / 4 failed — the same four pre-existing Windows-illegal-filename failures, unchanged; screens 19 passed; starter 3 passed (the new windows test plus the two existing); walker 4 passed; ttm unit 10 passed (the new emit test). No new failures.
- `cargo check -p tertium-compiler`: clean. `cargo check --workspace` hit the same environmental `rust-analyzer-proc-macro-srv` DLL lock (`LNK1104`) recorded in earlier legs; the changed crate checks clean on its own.
- The renderer checkout is untouched this increment, still at `35b01738`; no renderer-side changes to record.

Open items for the remaining Phase 5 work: the host request surface (typed storage and outbound HTTP for NWS), `languageTag` batch handling, the Weather journey on Windows, and the README status update. The Phase 4 open checks above stay open.

Increment 3 — the host request surface and batch presentation (leg 8):

- New `hosts/windows/Host/HostRequests.cs` runs the typed host operations off the UI thread, mirroring `hosts/apple/Sources/HostRequests.swift`: storage files named by the SHA-256 of the key under `%LOCALAPPDATA%\TertiumStorage` (a fixed-length name, never an app-supplied path), a missing read distinct from success, removal of an absent key a success, atomic writes through a unique temp file, disk-full HRESULT the only quota signal, and a delay capped at the host's 10-second timeout. Outcomes are the session's wire contract (`ok`/`missing`/`error` with `quota`/`unavailable`/`timeout`), because the session rejects any other combination.
- The host now hands off requests instead of failing on them. `MainWindow.xaml.cs` validates each request (nonzero request ID, the mounted page instance — startup requests carry page zero), tracks pending requests with entry identity so a late completion after a page replacement cannot drive the wrong page, and returns the outcome as a `result` event echoing the received wire kind. Requests run on a worker thread; the result returns through the dispatcher, never inline.
- Design decision — `attached` per mount, enqueued. The Phase 3 host dispatched `attached` inline inside the mount batch and only for the first page. That worked for the probe because its page has no load-hook updates, but the Weather load hook publishes updates on attach, and inline dispatch pushed them before the batch's own `createSurface`. The host now enqueues `attached` after the batch is applied and re-attaches every mount, the way the Apple host resets and enqueues per page.
- Design decision — the host detaches the superseded surface. The session emits no `deleteSurface`, and the renderer rejects a `createSurface` for an existing surface ID, so a route visited twice would fail to remount. On every page replacement the host pushes a v1.0 `deleteSurface` for the outgoing surface before the incoming messages, in the same ordered push. The detach is also correct when the replacement reuses the same surface ID.
- `themeMode` applies as `ElementTheme` on the window root (`Default` follows the platform). `ApplicationTheme` has no `Default` member in this SDK, so the window-content element carries the mapping. `languageTag` is tracked and logged; the renderer's culture is fixed at router creation, so translations ride the session's data-model labels rather than formatter functions — a platform mapping, recorded here, not a gap to fix in the first pass.
- `drawerLabels` rebuild a new drawer chrome: the toggle button is named with the session's open/close label, one button per route entry in the session's order, and a click dispatches a `navigate` push event. The manifest declares drawer routes, so without the drawer `/settings` is unreachable on Windows. The drawer is an in-flow panel, not an overlay — KISS, and the Phase 4 note about overlay backdrop targets does not apply to it.
- The generator copies `HostRequests.cs` with the rest of the shell (`emit` and its test pin the file list).
- Design decision — outbound HTTP stays in the session. The plan's "outbound HTTP behind the same session request boundary" is met the way the Apple targets meet it: the session request boundary carries typed storage and delay, and the NWS fetch rides the sample's own reqwest (native tokio + rustls), never a host adapter. The Web `fetch` adapter is the wasm-only spelling of the same client. A live Seattle NWS report cached through the boundary during this leg confirms the path end to end.
- `verify-uia.ps1` now defaults to the generated probe app (`TertiumApp.exe` under `samples/windows-probe/session/dist/windows`) with a `-ProcessName` parameter, because the Phase 3 script hardcoded the dev build's `Host.exe`.

Checks (host, interactive desktop session — the human was actively using the machine during this leg):

- `ttm build windows` on Weather builds the session DLL, the sibling renderer, and the host, and publishes `dist/windows/TertiumApp.exe`.
- First launch seeds through the boundary: `storageGet` language and theme return `missing`, `storageGet` locations returns `missing`, `storageSet` writes the five-city seed. `%LOCALAPPDATA%\TertiumStorage` holds the hashed locations file with the seed JSON; Home renders all five cities (UIA).
- Drawer opens with the session's labels; navigating to Settings removes the superseded Home surface from the tree (the detach works); the Settings page renders.
- Language: with `weather.language.v1` pre-set to `"es"` and a restart, Home renders "Ubicaciones guardadas"/"Agregar", the drawer shows "Inicio"/"Ajustes", the toggle is named "Abrir navegación", Settings shows "Idioma"/"Aplicar idioma"/"Modo oscuro: desactivado", and the host log reads `language es` — labels rebuilt from the restored language with no weather request. The picker itself was not driven by script this leg; the ChoicePicker is app logic covered by the sample's own tests, and the host-side disclosure path is what the pre-seed exercise verifies.
- Theme: toggling dark renders "Modo oscuro: activado" and writes `weather.theme.v1` as `"dark"`; the screenshot shows the window in the dark palette. The host log line `host request storageSet #4 → ok` is captured in the capture.
- Outbound HTTP: a cached Seattle report (`weather.report.v2.476062_-1223321`, KBFI observation with live NWS URLs and timestamps) appeared in the store during the leg. The city click was not driven by this leg's scripts — most plausibly the human's interaction with the live window — so it is recorded as observed evidence of the fetch-and-cache path, not as a scripted check.
- Probe regression: `ttm build windows` on the probe session builds, and the validation journey re-runs on the new shell: AB yields the error fixture's status, the draft survives the patch, ABC is accepted. Screenshots `host-ab.png` / `host-abc.png`.
- `cargo test -p tertium-compiler --no-fail-fast`: discovery 10 passed / 4 failed — the same four pre-existing Windows-illegal-filename failures, unchanged; screens 19 passed; starter 3 passed; walker 4 passed; ttm unit 10 passed (the emit test pins the new shell file). No new failures. `ttm check` in Weather: "Checked 3 screen(s)".
- Environment notes, recorded not fixed: screenshots needed the `AttachThreadInput` foreground trick because the human's session held the foreground, and `PrintWindow` refuses the WinUI compositor window; the UIA tree lags realization after navigation until a window state change (minimize/restore) forces it, so the journey scripts settle the window before querying; `HasKeyboardFocus` reads False while the human's window holds focus — the same class of environmental limitation as the Phase 4 keystroke re-run.

Open items for the remaining Phase 5 work: the Weather journey recorded end to end (add and remove saved locations driven, offline NWS fixture states, storage restoration written up), and the README status update. The Phase 4 open checks above stay open.
Increment 4 — the Weather journey and the offline NWS seam (leg 9):

- The sample's NWS seam now reaches the fixtures on Windows. `LiveNws::from_env` in `samples/weather/src/nws.rs` honors `TERTIUM_NWS_BASE` on `target_os = "windows"` as well as the iOS simulator, so the journey runs the app against the bundled fixtures through the same local fixture server the iOS harness uses (`samples/ios-probe/fixture-server.py`, which serves `fixtures/nws` and enforces the native identification header the session sends). Devices and browsers keep the production API; the sample's own tests still serve fixtures from the Rust test server.
- Renderer fix, recorded per the coupling rule: commit `41d19a09` on `a2ui-1.0`, on top of `35b01738`. `VisibilityContainer` handed its parent a view that collapsed whenever the bound flag started false. The container row planners (`ColumnAdapter.Rebuild`, and the same skip in `Row.cs`) drop Collapsed children when they rebuild, and a child's visibility change never re-runs that rebuild — so a container hidden at creation never re-entered layout. The Weather location page mounts both of its root children as VisibilityContainers, so on Windows the whole surface rendered empty. The adapter now hands the parent a slot that stays visible and carries the bound collapse on an inner wrapper; the change stays inside the Phase 4 reserved adapter path. The card test now mounts the production `ColumnAdapter` as the Column substitute and adds a hidden-at-creation regression (a container whose flag starts false keeps a visible slot in the plan and enters layout when the model shows it); the renderer's full default suite exits 0.
- How the diagnosis went, for the record: the session side was proven correct first (`page_1::tests::location_flows_against_the_fixture_server` passes), then a host push log proved the full report — observation plus fourteen periods — reached the renderer (its diagnostics logged fourteen "Image blocked" warnings for the fixture icons), while host-side panel introspection showed the surface root as an empty grid. That split (messages applied, visual tree empty) is what pointed at the row planner's Collapsed skip. The host's temporary diagnostics and panel dump were removed before commit.
- The journey lives in `samples/weather/verify-journey.ps1`: UI-Automation-driven, offline against the fixture server, owning the server's lifecycle and refusing a port that is already in use. All ten steps passed on the host (`JOURNEY=PASS`):
  1. A clean first launch seeds the five cities in order and writes them through the storage boundary.
  2. The add sheet saves a sixth city (Denver) and the row appears.
  3. Seattle's page renders the fixture report: observation, its timestamp mark, and the forecast; the fixture server's request log shows the points, forecast, stations, and observation paths.
  4. Chicago renders its fixture report beside the observation.
  5. New York — unmapped by the fixture server — drives the no-coverage state.
  6. The delete removes the added city's row.
  7. A restart restores the stored list; the deleted city stays deleted.
  8. The language change (picker → Español → apply) rebuilds the labels in Spanish with no weather request: the fixture server's request count is unchanged across the change (10 → 10).
  9. The theme toggle states its new mode and the host log records the write (`storageSet ok`).
  10. A second restart restores language, list, and theme together.
  Screenshots: `weather-journey-01-home-en.png` through `weather-journey-10-restored-es-dark.png` under `specs/windows-screenshots/`.
- Platform mappings recorded, not fixed:
  - The shared python fixture server serves `broken/observation.json` for KORD, so the observation-failure retry state is not reachable through it; the sample's session tests drive that state against the Rust test server, which maps KORD to a missing file. The Windows journey drives the success states (Seattle, Chicago) and the no-coverage state (New York) offline.
  - The renderer blocks image media by default, so the fixture report renders text-only; icons are not part of the journey checks.
  - The cache's "Updated" mark renders only while a stale section refreshes; a fresh cache renders without it, so the journey asserts the observation's timestamp mark instead.
- Environment notes, recorded not fixed: the journey settles the window (minimize/restore) between UIA polls because the tree lags realization after navigation; screenshots use the `AttachThreadInput` foreground trick because `PrintWindow` refuses the WinUI compositor window; the human was actively using the desktop during the leg, the same environmental class leg 8 recorded.
- Checks: `cargo test` in `samples/weather` passes (54 tests) after the seam edit; the renderer card test `A2UI_CARD=VisibilityContainer` passes with the regression; the renderer's full default suite exits 0; `ttm build windows` on Weather builds and publishes `dist/windows/TertiumApp.exe`; the journey above passes end to end.
- Open items: the screen-reader checks stay open, as the other status docs record, and the Phase 4 open checks above stay open.

Final review (leg 10, attempt 1 of at most three):

- Scope: the whole relay result against the charter and the plan, at tertium-ui `f8d9819` and renderer `41d19a09`.
- Corroborating checks the reviewer re-ran on the clean tree at those commits: `cargo test -p tertium-windows-bridge` 3 passed; `cargo test -p tertium-controls` 2 passed, including the windows adapter-pointer pin; `cargo test -p tertium-compiler --test starter` 3 passed, including the windows registry export. Structural spot checks confirmed on disk: the `TERTIUM_NWS_BASE` seam, `HostRequests.cs`, the `ttm build windows` generator and template, the `languageTag` batch handling, the registry's `tertium_windows_open` export, the ten journey screenshots, and the packet's Git exclusion. The renderer checkout is clean at `41d19a09` and every renderer-side change is recorded above.
- Findings, both record hygiene rather than implementation, corrected in this leg's commit:
  - The increment-4 open-items line above claimed the README update remained; the README landed in `f8d9819` and the line was stale. Corrected.
  - The `windows` entry's version suffix in `crates/tertium-compiler/support/renderers.json` still named `35b01738`. The suffix tracks the consumed renderer commit by the Phase 4 convention, the consumed commit is now `41d19a09`, and no code or test pins the string (only the web entry is pin-tested), so the entry now names `41d19a09`.
- Verdict: approved. Every plan item is implemented and recorded; the Weather journey's checks are recorded with screenshots; no concrete, evidence-backed in-scope blocker remains. The open checks stay open by design: the screen-reader checks per the plan, and the Phase 4 keystroke re-run waits on an unlocked desktop.

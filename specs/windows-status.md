# Windows status

This document records test evidence for the Windows work in the [Windows target plan](windows-target.md). A local run does not establish signed-distribution support, ARM64, or accessibility behavior.

## Decision record

Windows is a target built on the existing WinUI 3 A2UI renderer from the OpenClaw checkout, consumed through a local project reference. There is no NuGet package, so the build couples to a sibling checkout. The full rationale and the phase plan live in [windows-target.md](windows-target.md). The earlier `WinUI-Renderer-Plan.md` proposal is stale and removed; it predates finding the OpenClaw renderer to build upon.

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
- [ ] `ttm check` end to end on a scratch app with `"targets": ["windows"]` (rides with Phase 3's probe session app).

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

Checks still open by later phases: everything in Phases 3 through 5 of the plan.
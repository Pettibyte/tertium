# macOS app target plan

This plan adds a `macos` build target: a native SwiftUI host on macOS, built on the pinned A2UI SwiftUI renderer and the existing Rust session boundary. Mac Catalyst is explicitly not the foundation; it is rejected as a porting technology that would force iPad-idiom adaptation work into the platform shell.

## Decisions

- **Native macOS host, not Catalyst.** The pinned renderer (`v0.13.0+swift`, `f30d0c1`) already declares `platforms: [.iOS(.v17), .macOS(.v14)]` and its `A2UISwiftUI` renderer has no UIKit imports. The work is a host shell, a build generator, and desktop UX — not a new renderer. This resolves the inconsistency between `specs/Framework.md` ("Mac via Catalyst") and `specs/CONCEPT.md` ("evaluate native SwiftUI on macOS first") in favor of the latter.
- **Probe first.** A small macOS probe app mounts `BasicCatalogSwiftUI` and renders the shared fixtures in `tests/session/fixtures/` before any generator work. If the renderer misbehaves on macOS, that is a renderer decision, not a generator problem.
- **New manifest key.** `macos.bundleId`, mirroring `ios.bundleId`. macOS is its own target with its own identity.
- **Minimum deployment target: macOS 14 (Sonoma).** Matches the pinned renderer's `.macOS(.v14)` declaration and the intake package in `hosts/ios/Package.swift`.
- **First milestone shell is minimal.** A window, a menu bar with at least App and Quit, and external links via `NSWorkspace.shared.open`. Drawer-to-sidebar adaptation, keyboard focus, shortcuts, and window sizing are deferred to a later desktop UX milestone.
- **Shared host sources.** The platform-neutral shell currently in `hosts/ios/Sources` becomes one source set compiled by both the iOS and macOS targets, with `#if os(macOS)` seams where the platforms differ. The only UIKit API in the iOS shell today is `UIApplication.shared.open(url)` in `GeneratedApp.swift`; its macOS counterpart is `NSWorkspace.shared.open`. Storage (`FileManager`), lifecycle (`scenePhase`), and links (`NSUserActivity`) are already portable.
- **Rust side.** The C ABI bridge over `TertiumAppSession` is platform-neutral. macOS builds use the Tier 1 darwin targets (`x86_64-apple-darwin` on the Intel `macvm`, `aarch64-apple-darwin` on Apple silicon) instead of today's Simulator-only `*-apple-ios` targets. No simulator is needed; macOS apps run directly.
- **Evidence lives in a new status doc.** Results are recorded in a new `specs/macos-status.md`, mirroring `specs/iOS-Status.md`. A macOS pass does not establish signed-distribution support or VoiceOver behavior.

## Phase dependencies and verification tags

Phase 0 gates everything: its headless checks passed, and its open console-session checks do not block later phases. Phases 2 and 3 are independent of each other. Phase 4 needs 2 and 3. Phase 5 needs 4. Phase 6 closes out. No phase before 4 may add a `ttm build macos` dispatch; the CLI arrives with the generator that backs it.

Each phase is tagged `[headless]` or `[macvm]`, and mixed phases tag the items that differ. Headless items complete and verify in the devcontainer. `macvm` items need the QEMU macOS guest over SSH; items that additionally need a window server session say so. Do what you can headless; record `macvm`-only items as open rather than blocking on them.

## Phase 0 — Renderer validation probe `[macvm]`

Goal: prove the pinned SwiftUI renderer works on macOS before building anything around it.

- [x] Scaffold `samples/macos-probe` mirroring `samples/ios-probe`: a minimal macOS SwiftUI app that mounts `BasicCatalogSwiftUI` and renders the shared form in `tests/session/fixtures/` in strict validation mode.
- [x] Pin the same renderer revision (`f30d0c1bf36cdb69e6ed3ed412c17737b7b8575f`) used by `hosts/ios/Package.swift`.
- [x] Build and run on `macvm` over SSH (QEMU macOS guest, Intel `x86_64`). Note: cargo/rustup are not on the login PATH there; `~/.cargo/bin` exists. The guest has no console session, so the probe runs headless (`--check`, `--snapshot`); the GUI window mode needs a console session and is an open check.
- [x] Verify Basic Catalog controls render on macOS. The `--snapshot` offscreen render shows the `TextField` and "Check code" `Button`; the text field label needs a real-session check (see the status doc caveats).
- [ ] Verify `@path` bindings: typing updates the bound value without losing focus. Binding resolution and the action context pass headlessly; focus during typing needs a console session.
- [x] Verify actions: submitting the form emits the expected action. The headless check triggers the submit node the way the button does and matches the emitted action against `action.json`.
- [ ] Record focus behavior with VoiceOver for Mac (or note it as an open manual check, as the iOS status does).
- [x] Capture a screenshot of the rendered window. Headless `ImageRenderer` snapshot; a console-session capture remains open.
- [x] Write the results into `specs/macos-status.md`.

Exit criterion (met headlessly on 2026-12-16): the probe renders the fixture and passes binding and action checks. A failure here stops the plan and reopens the renderer decision. Console-session checks stay open but do not block later phases.

## Phase 1 — Decision and documentation consistency `[headless]`

Goal: the specs stop contradicting each other about Mac.

- [x] Update `specs/Framework.md`: replace "(Mac via Catalyst)" with the native macOS host.
- [x] Update `specs/Renderer-Candidates.md` with the macOS evaluation outcome from Phase 0. (Outcome marked "evaluation in progress"; fill in the evidence after Phase 0 runs.)
- [x] Confirm `specs/CONCEPT.md` wording matches the decision (it already prefers native SwiftUI; only reconcile if Phase 0 changed anything).
- [x] Note the decision in `specs/macos-status.md`: native host chosen, Catalyst rejected as the foundation.

Exit criterion: `Framework.md`, `Renderer-Candidates.md`, `CONCEPT.md`, and `macos-status.md` all describe a native SwiftUI macOS host, and no document describes Catalyst as the macOS foundation.

## Phase 2 — Target whitelist and manifest `[headless]`

Goal: the compiler library accepts a macOS target and validates its manifest key. This is a library-only slice: no `ttm build macos` dispatch yet; the CLI arrives in Phase 4 with the generator that backs it.

- [x] Add `"macos"` to the target whitelist in `crates/tertium-compiler/src/project.rs` (previously accepted only `web | android | ios`).
- [x] Add a `Macos` manifest struct with `macos.bundleId`, camelCase, `deny_unknown_fields`, mirroring `Ios`.
- [x] Extend the bundle-id validation loop so `macos` requires a non-empty `macos.bundleId` when the target is selected or the key is present.
- [x] Carry `macos_bundle_id` through `Project`, mirroring `ios_bundle_id`.
- [x] Add or extend compiler tests for manifest validation and target selection.
- [x] Keep existing web and iOS behavior unchanged; run the workspace tests in the devcontainer.

Exit criterion (met on 2026-12-17): discovery accepts a manifest selecting `macos` with a non-empty `macos.bundleId`, and rejects a missing or empty `macos.bundleId` with a clear error; workspace tests pass in the devcontainer. `ttm build macos` has no build path yet and reports `Target "macos" is not supported by this development CLI`; the usage string and the dispatch land with the Phase 4 generator.

## Phase 3 — Shared host shell `[headless + macvm]`

Goal: one shell source set compiles for both iOS and macOS. The functional requirement is the seams; the physical source move is optional cosmetics.

Required (the macOS target cannot compile or behave without these):

- [x] Introduce `#if os(macOS)` seams at the platform differences:
  - [x] External link opening: `NSWorkspace.shared.open` on macOS, `UIApplication.shared.open` on iOS. `[headless]` to write; `[macvm]` to verify the macOS branch compiles. Both branches compiled on `macvm` (macOS scratch build and the iOS generated-app build).
  - [ ] Menu bar: verify the default SwiftUI menu (App menu with Quit) appears on macOS; add File commands only if the generated app needs them. `[macvm, needs a console session]` — open check in `macos-status.md`; no code was needed, the generated app requires no File commands.
  - [ ] Window sizing and default window behavior for desktop. `[macvm, needs a console session]` — open check in `macos-status.md`; the default `WindowGroup` behavior stands until the deferred desktop UX work.
  - [x] Drawer toolbar placement (found during Phase 3, not in the original list): `.topBarLeading` is unavailable on macOS, so the seam uses `.automatic` there.
- [x] Keep `scenePhase`-based lifecycle and `NSUserActivity` links as-is; confirm both exist on macOS SwiftUI. `[headless]` to confirm from the SwiftUI API; `[macvm]` to confirm by compiling. Confirmed from the macOS 26.2 SDK (`scenePhase` macOS 11+, `onContinueUserActivity` on macOS views, `NSUserActivityTypeBrowsingWeb` in Foundation) and by compiling both targets.
- [x] One source set, not a fork: both platform targets build the same shell files. Satisfying this with the files staying in `hosts/ios/Sources` (copied by each generator, as the iOS build does today) is acceptable; see the optional item below.

Optional (cosmetic; defer without blocking Phase 4):

- [ ] Move the platform-neutral shell sources out of `hosts/ios/Sources` into a shared location consumed by both platform targets. Only do this if it simplifies the generators; the seam work above does not require it. Deferred: both generators can copy the same files from `hosts/ios/Sources`.

Verification:

- [x] Keep the iOS intake tests passing: `swift test --package-path hosts/ios --force-resolved-versions` on `macvm`. `[macvm]` 4/4 passed on 2026-12-17.
- [x] Keep the existing iOS generated-app build passing unchanged. `[macvm]` A fresh `ttm new` + `ttm check` + `ttm build ios` produced `dist/ios/TertiumApp.app` on 2026-12-17 with the seamed shell.
- [x] The macOS side of the seams compiles: a macOS-target compile of the shared shell succeeds. `[macvm]` A SwiftPM scratch package mirroring the generated app's module set built the whole shell for macOS with zero errors on 2026-12-17; see `macos-status.md`.

Exit criterion (met on 2026-12-17): the shared shell compiles for both platforms with the seams in place, the iOS intake tests and generated-app build still pass on `macvm`, and the optional source move is deferred as noted above. The menu-bar and window-sizing checks need a console session and stay open in `macos-status.md`.

## Phase 4 — macOS build generator `[headless + macvm]`

Goal: `ttm build macos` produces a runnable app in `dist/macos/`. Needs Phases 2 and 3.

- [x] Add `crates/tertium-compiler/src/generate/macos.rs`, mirroring `generate/ios.rs`. `[headless]` to write and unit-test. Met on 2026-12-17; the control and link helpers are shared with `generate/ios.rs` (parameterized by target) so the two generators cannot drift.
- [x] Add `crates/tertium-compiler/templates/macos/project.pbxproj` with `SDKROOT = macosx`, `SUPPORTED_PLATFORMS = macosx`, `LSMinimumSystemVersion = 14.0`, and no Simulator settings. `[headless]`. Met on 2026-12-17; `MACOSX_DEPLOYMENT_TARGET = 14.0` drives the generated Info.plist's `LSMinimumSystemVersion = 14.0` (verified with `plutil` on `macvm`).
- [x] Add the `ttm build macos` CLI path in `crates/tertium-compiler/src/main.rs`, including the "macos is not a selected target" check and the updated usage string, wired to the generator above. `[headless]`. Met on 2026-12-17; verified on `macvm`.
- [x] Build the Rust static library against `x86_64-apple-darwin` (Intel `macvm`) or `aarch64-apple-darwin` (Apple silicon) and link it via `TERTIUM_RUST_ARCHIVE`, as the iOS build does. `[macvm]`. Met on 2026-12-17 on Intel `macvm`: `cargo rustc --release --target x86_64-apple-darwin --crate-type staticlib` feeds `TERTIUM_RUST_ARCHIVE`; the four `tertium_ios_*` C ABI symbols are present in `TertiumApp.debug.dylib`.
- [x] Reuse the C ABI bridge over `TertiumAppSession`. Naming criterion: if this phase links the existing `tertium-ios-bridge` crate unchanged, rename it to a platform-neutral name (for example `tertium-bridge`) in this phase; otherwise keep the iOS name and do not fork it. `[headless]`. Met on 2026-12-17: the crate links unchanged, so it is renamed `tertium-bridge` and moved to `hosts/bridge`. The Cargo package is renamed only; the C symbol names (`tertium_ios_*`) and `tertium_ios.h` are the matched-build ABI the shared shell calls, so they keep their names.
- [x] Reuse the shared shell sources from Phase 3; apply macOS control implementations where the registry needs a `macos` key. `[headless]` to write; `[macvm]` to build. Met on 2026-12-17: `renderers.json` and the control macro accept `macos`, and `tertium-controls` points its `macos` key at the same platform-neutral `TertiumControls.swift`.
- [x] Require `macos.bundleId` and an index page at `/`, matching the iOS build's gates. `[headless]`. Met on 2026-12-17; unit-tested in `generate/macos.rs`.
- [x] Reject non-macOS build hosts with a clear error, as the iOS build does for non-macOS hosts. `[headless]`. Met on 2026-12-17: `the macOS build needs macOS with Xcode`, unit-tested.
- [x] Emit link entitlement and association files under `.tertium/hosts/macos/` and `dist/macos/.well-known/` when `links.origin` is present, mirroring the iOS behavior. `[headless]`. Met on 2026-12-17 via the shared `link_files` helper; unit-tested. As on iOS, a local build does not exercise association.

Exit criterion (met on 2026-12-17): on a macOS host, `ttm check` followed by `ttm build macos` produces `dist/macos/TertiumApp.app` linked against the darwin Rust library, the gate errors fire for a missing `macos.bundleId` or missing index page, a non-macOS host gets a clear error, and `ttm` usage lists `macos`.

## Phase 5 — Generated-app verification `[macvm]`

Goal: a generated app runs on macOS, not just the probe. Needs Phase 4. GUI checks need a console session on `macvm` or a physical Mac; the build and `ttm` checks do not.

- [x] Generate an app with `ttm new`, `ttm check`, and `ttm build macos`. `[headless on macvm: no window server needed]` Met on 2026-12-17; the `macoscheck` evidence in the Phase 4 section of `macos-status.md` covers this step.
- [ ] Run the app and verify the form renders, bindings work, actions reach Rust, and validation errors display. `[macvm console session or physical Mac]` Open check: `macvm` has no console session. Recorded in `macos-status.md`.
- [ ] Verify external links open through `NSWorkspace`. `[macvm console session or physical Mac]` Open check: `macvm` has no console session. Recorded in `macos-status.md`.
- [ ] Verify the menu bar (App menu, Quit) and basic keyboard behavior. `[macvm console session or physical Mac]` Open check: `macvm` has no console session. Recorded in `macos-status.md`.
- [x] Record results, screenshots, and any gaps in `specs/macos-status.md`. `[headless]` Met on 2026-12-17: the Phase 5 section and the milestone status table record the evidence and the open console checks. No new screenshots exist; the Phase 0 headless snapshot stands.

Exit criterion: the generated app launches on macOS and the checks above pass, or every gap is recorded as an open check in `specs/macos-status.md` with the reason (for example no console session on `macvm`).

## Phase 6 — Close-out `[headless + macvm]`

Goal: documentation and the plan reflect what was built. Needs all earlier phases.

- [x] Update `hosts/ios/README.md` cross-references if the shared-source move changed paths. `[headless]` Met on 2026-12-17: the optional source move was deferred, and the bridge move changed no path this README references. Fixed a stale link: the docs refactor moved `iOS-Status.md` to `specs/`; `hosts/ios/README.md`, `samples/ios-probe/README.md`, and `DEVELOPMENT.md` pointed at `docs/`. Historical tables in `specs/M1-M5-improvements.md` stay untouched.
- [x] Add a macOS section to the build documentation if `docs/build-and-deploy.md` covers platform builds. `[headless]` Met on 2026-12-17: the doc covers platform builds. Added "Build the macOS app" and the macOS diagnostics command, and fixed the broken README link at the top of the doc.
- [x] Confirm the workspace test suite passes in the devcontainer and the macOS checks pass on `macvm`. `[headless + macvm]` Met on 2026-12-17: `cargo test --workspace` green in the devcontainer (80 tests, 0 failures); on `macvm` the macOS generated-app build, the iOS regression build, and the Swift intake tests passed again on the current tree. Results in `macos-status.md`.
- [x] Update this plan's checkboxes and record the milestone status table, mirroring `specs/iOS-Status.md`. `[headless]` Met on 2026-12-17: the checkboxes above and the "Milestone status" table in `macos-status.md`.

Exit criterion: docs no longer contradict the built target, both test lanes are green or their open gaps are recorded, and this plan's checkboxes match reality.

## Deferred work (explicitly out of scope for the first milestone)

- Drawer-to-`NavigationSplitView` sidebar adaptation.
- Keyboard focus management and application shortcuts.
- Window sizing polish and multi-window behavior.
- Signed distribution, notarization, and App Store packaging.
- Catalyst as a later distribution shortcut for app teams; not the framework foundation.
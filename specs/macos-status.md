# macOS status

This document records test evidence for the macOS work in the [macOS app target plan](macos-app-target.md). It mirrors the [iOS status log](iOS-Status.md). A local run does not establish signed-distribution support or VoiceOver behavior.

## Decision record

macOS is a native SwiftUI host on the pinned A2UI SwiftUI renderer and the existing Rust session boundary. Mac Catalyst is not the foundation. The pinned package declares `platforms: [.iOS(.v17), .macOS(.v14)]`, its `A2UISwiftUI` renderer has no UIKit imports, and the iOS host shell is nearly platform-neutral. The full rationale and the phase plan live in [macos-app-target.md](macos-app-target.md). This resolves the earlier "Mac via Catalyst" note in [Framework.md](Framework.md) in favor of [CONCEPT.md](CONCEPT.md), which already preferred evaluating native SwiftUI on macOS first.

## Test environment

- QEMU macOS guest `macvm`: macOS 26.7.3 (25G342), Intel (`x86_64`), reached over SSH from the devcontainer.
- Xcode 26.2 toolchain, Swift 6.2.3. The probe builds with `swift build -c release` in about 75 seconds on first build.
- The guest has no console (window server) session: `screencapture` reports "could not create image from display" and System Events cannot see GUI processes. A GUI window therefore cannot be opened or captured on `macvm` over SSH. All Phase 0 evidence below is headless: the probe runs the renderer pipeline without a window, and rendering is evidenced with an offscreen `ImageRenderer` snapshot.

## Phase 0 — Renderer validation probe

Status: headless verification passed on `macvm` on 2026-12-16. [`samples/macos-probe`](../samples/macos-probe/README.md) mounts `BasicCatalogSwiftUI` and renders the shared fixtures in `tests/session/fixtures/` in strict validation mode. The probe has three modes: the GUI window (default), `--check` (headless pipeline), and `--snapshot <path>` (offscreen PNG of the rendered surface).

`MacOSProbe --check` output on `macvm`:

```text
PASS: surface fixture applies
PASS: initial data model exposes /reference
PASS: submit action resolves
PASS: action emission matches fixture
PASS: validation-update sets /status
```

What this establishes:

- The pinned renderer core creates the shared form surface on macOS (`createSurface` applies in strict mode).
- The bound data model resolves: `/reference` exists after creation, and the triggered submit action carries `context.reference == "AB"` exactly as the `action.json` fixture expects. This covers `@path` binding resolution and action emission without a click.
- The `validation-update` patch writes `/status` ("Enter at least three characters.") on the same surface.

`MacOSProbe --snapshot` produced [probe-headless.png](macos-screenshots/probe-headless.png): the `TextField` and the "Check code" `Button` render through `ImageRenderer` on macOS. Caveat: offscreen rendering does not fully exercise AppKit view behavior. The text field shows a placeholder-style yellow bar and a no-entry glyph, and the "Reference code" label is not visible in the snapshot. Whether that is an `ImageRenderer` artifact or a real macOS rendering gap is open until a console session can verify it.

Checks still open (need a macOS console session or a physical Mac):

- [ ] Window rendering in a real session, including the text field label and the snapshot caveats above.
- [ ] Typing updates the bound value without losing focus.
- [ ] VoiceOver for Mac focus behavior.

Phase 0 exit criterion ("the probe renders the fixture and passes binding and action checks") is met headlessly. The open checks above do not block Phase 1, but they should close before the macOS target is called supported.

## Phase 2 — Target whitelist and manifest

Status: implemented and tested in the devcontainer, committed as `8da96a1`. `cargo test -p tertium-compiler` is green (13 discovery tests cover accepting a `macos` target, carrying `macos.bundleId`, accepting the key without the selected target, and rejecting a missing, empty, or unknown-field `macos` manifest with a `macos.bundleId` error), and the full workspace suite passed in the devcontainer on 2026-12-17. `ttm build macos` reports `Target "macos" is not supported by this development CLI`: no build path exists yet, which is the intended Phase 2 state. The CLI dispatch and the updated usage string arrive with the Phase 4 generator.

## Phase 3 — Shared host shell

Status: verified on `macvm` on 2026-12-17. The shell in `hosts/ios/Sources` is one source set for both platforms; the platform differences are now `#if os(macOS)` seams in `GeneratedApp.swift`:

- External link opening: `NSWorkspace.shared.open` on macOS, `UIApplication.shared.open` on iOS, behind a guarded `import AppKit`.
- Drawer toolbar placement: the macOS 26.2 SDK marks `ToolbarItemPlacement.topBarLeading` (and `.topBarTrailing`) `@available(macOS, unavailable)`, a platform difference the plan did not list. The seam uses `.automatic` on macOS and keeps `.topBarLeading` on iOS. Desktop placement polish stays deferred.

Everything else is platform-neutral and unchanged: `scenePhase` lifecycle, `NSUserActivity` continuation links, `FileManager` storage, CryptoKit hashing, and the C bridge over `TertiumAppSession`. The macOS SDK confirms the lifecycle APIs exist: `scenePhase` is available on macOS 11+, `onContinueUserActivity` exists on macOS views, and `NSUserActivityTypeBrowsingWeb` is declared in Foundation's `NSUserActivity.h` on macOS.

Checks on `macvm`:

- macOS compile of the shared shell: a scratch SwiftPM package (`~/tertium-shellcheck`) declares the same module set the generated app links (A2UISwiftCore, A2UISwiftUI, BasicCatalog, BasicCatalogSwiftUI, JSONSchema, OrderedJSON at the pinned a2ui revision) and compiles all six shell sources plus a stub `GeneratedControls` for macOS. The C bridge arrives through `-import-objc-header tertium_ios.h`, the same mechanism the generated Xcode project uses (`SWIFT_OBJC_BRIDGING_HEADER`). `swift build` finished with zero errors in Swift 6 mode at the macOS 14 deployment target. The scratch package is verification scaffolding, not a delivered target; Phase 4's generator makes the real build path.
- A first attempt stored the placement seam in a global `let`. Swift 6 mode rejected it on both targets because `ToolbarItemPlacement` is not `Sendable`; the seam is a computed property instead. The failure was useful evidence that both platform branches compile the same source set.
- iOS intake tests: `swift test --package-path hosts/ios --force-resolved-versions` passed 4/4 (`WireFixtureTests`).
- iOS generated-app build: a fresh `ttm new ioscheck` with `targets: ["web", "ios"]` and `ios.bundleId`, then `ttm check` (1 screen) and `ttm build ios`, produced `** BUILD SUCCEEDED **` and `dist/ios/TertiumApp.app` on 2026-12-17, with the seamed shell compiled for `x86_64-apple-ios`.

Open checks (need a macOS console session or a physical Mac, in addition to the Phase 0 checks above):

- [ ] The default SwiftUI menu bar (App menu with Quit) appears in the generated macOS app. No code was added: the generated app needs no File commands.
- [ ] Desktop window sizing and default window behavior. The default `WindowGroup` behavior stands until the deferred desktop UX work.

The optional move of the shell sources out of `hosts/ios/Sources` is deferred: both platform generators can copy the same files, as the iOS build does today.

Phase 3 exit criterion is met: the shared shell compiles for both platforms with the seams in place, and the iOS intake tests and generated-app build pass on `macvm`.

## Phase 4 — macOS build generator

Status: implemented; build verified on `macvm` on 2026-12-17. `ttm build macos` generates `.tertium/hosts/macos/` from the same shared shell sources as the iOS build, compiles the app's Rust static library against `x86_64-apple-darwin`, links it via `TERTIUM_RUST_ARCHIVE`, and copies `dist/macos/TertiumApp.app`.

- Bridge rename: `tertium-ios-bridge` became `tertium-bridge` and moved to `hosts/bridge`, per the plan's naming criterion (the macOS build links the crate unchanged, so it is renamed rather than forked). Only the Cargo package was renamed: the C ABI symbols `tertium_ios_*` and the header `tertium_ios.h` keep their names because they are the matched-build ABI the shared shell calls. The starter template now depends on the bridge under `cfg(any(target_os = "ios", target_os = "macos"))`, and the release check requires it when either target is selected. One mechanical code fix accompanied the move: a test `include_str!` fixture path.
- Registry: the generated registry include now also covers `target_os = "macos"`, and the `tertium_ios_open` C export is emitted for either Apple target. This exposed a real bug on a macOS host: the contract helper compiles the library before the real registry exists. `ttm check` now writes a placeholder `registry.rs` before the contract run, and the registry step replaces it once the screens are checked.
- Controls: `renderers.json` verifies the `macos` target on the pinned SwiftUI renderer, the control macro accepts a `macos` key, and `tertium-controls` points its `macos` key at the same platform-neutral `TertiumControls.swift` as `ios`.

Checks on `macvm` (2026-12-17):

- `ttm new macoscheck` (targets `web` + `macos`, `macos.bundleId`), `ttm check` (1 screen), then `ttm build macos` produced `** BUILD SUCCEEDED **` and `dist/macos/TertiumApp.app`.
- `plutil` on the built app: `LSMinimumSystemVersion = 14.0` (from `MACOSX_DEPLOYMENT_TARGET`), `CFBundleIdentifier = org.tertium.macoscheck`, `CFBundleDisplayName = macoscheck`; the binary is ad-hoc signed (`Signature=adhoc`, no developer account needed).
- All four `tertium_ios_*` C ABI symbols are present in `Contents/MacOS/TertiumApp.debug.dylib` (Xcode places the code in the debug dylib on Debug builds); `Contents/Resources` holds `control-catalogs.json`, `tertium-drawer.json`, and `tertium-theme.json`.
- `ttm build macos` without the `macos` target reports `macos is not a selected target`; `ttm` usage lists `build macos`.
- Regression lanes green: a fresh iOS app (`ttm new` + `ttm check` + `ttm build ios`) built with `** BUILD SUCCEEDED **`, and the Swift intake tests passed 4/4.

Headless checks: `cargo test --workspace` is green in the devcontainer, including the new `generate/macos.rs` tests (macOS control implementations, macOS link-file wording, gate order before the host check, and non-macOS host rejection: `the macOS build needs macOS with Xcode`).

Not exercised: the link-entitlement and association output shares the iOS `link_files` helper and is unit-tested, but no `macvm` app declared `links.origin`, so an actual build never wrote those files (the same caveat as the iOS Simulator build).

The Phase 5 headless step (generate an app with `ttm new`, `ttm check`, and `ttm build macos`) is covered by the `macoscheck` evidence above. Phase 4 adds no new open checks; the Phase 3 console-session items remain open, and the generated app's launch behavior is Phase 5 work.

## Phase 5 — Generated-app verification

Status: the headless step passed on `macvm` on 2026-12-17. `ttm new`, `ttm check`, and `ttm build macos` produced `dist/macos/TertiumApp.app` for a generated app (the `macoscheck` evidence in the Phase 4 section). The app runs directly on macOS; there is no Simulator step. The re-run on the close-out tree confirmed the same build (see the Phase 6 section).

The remaining checks need a macOS console session: `macvm` has no window server reachable over SSH, but on 2026-12-17 the human connected over VNC and captured the running Weather app. Those captures close the first check and part of the second:

- [x] The generated app launches and the form renders. Confirmed on 2026-12-17: the human's VNC captures show the generated Weather app running, Home rendering the live NWS report, and the Add sheet presenting the native modal.
- [ ] Bindings work, actions reach Rust, and validation errors display. The live report proves the action → Rust → NWS → render round trip; validation-error display was not captured.
- [ ] External links open through `NSWorkspace`.
- [ ] The menu bar (App menu, Quit) and basic keyboard behavior work.

Phase 5 exit criterion is met in the recorded-gap form: every remaining gap is recorded as an open check with the reason (no window server over SSH; the VNC route can close them). The 2026-12-17 captures are saved as [chicago-macos.png](../docs/screenshots/chicago-macos.png) and [add-sheet-macos.png](../docs/screenshots/add-sheet-macos.png).

## Phase 6 — Close-out

Status: complete on 2026-12-17.

- `docs/build-and-deploy.md` gained a "Build the macOS app" section and the macOS diagnostics command. The doc's top link to the README no longer points outside the repository.
- `hosts/ios/README.md`, `samples/ios-probe/README.md`, and `DEVELOPMENT.md` pointed at `docs/iOS-Status.md`, but the docs refactor moved that file to `specs/`. The links now point at `specs/iOS-Status.md`. The bridge move changed no path these files reference. The historical tables in `specs/M1-M5-improvements.md` keep their old paths on purpose.
- `specs/Plan.md` and `specs/WinUI-Renderer-Plan.md` referenced `hosts/ios/bridge/tertium_ios.h`. The header moved to `hosts/bridge/tertium_ios.h` in the Phase 4 rename. The references now point at the new path.
- The plan's Phase 5 and Phase 6 checkboxes match reality, and the milestone status table below mirrors `specs/iOS-Status.md`.

Final test-lane confirmation on 2026-12-17, on the close-out tree:

- Devcontainer: `cargo test --workspace` passed (80 tests, 0 failures), including the `generate/macos.rs` tests.
- `macvm`: `ttm check` and `ttm build macos` rebuilt `~/macoscheck` from the synced tree. `plutil` shows `LSMinimumSystemVersion = 14.0` and `CFBundleIdentifier = org.tertium.macoscheck`, the app is ad-hoc signed, and the debug dylib holds all four `tertium_ios_*` symbols.
- `macvm`: the iOS regression build (`~/ioscheck2`) produced `dist/ios/TertiumApp.app`, and the Swift intake tests passed 4/4.

Phase 6 exit criterion is met: the docs record the built target, both test lanes pass, and the plan's checkboxes match reality. The console-session checks stay open in this document for the human's signoff.

## Post-relay follow-ups (2026-12-18)

Three follow-up changes landed after the relay closed, on human direction.

### Host rename: `hosts/ios` → `hosts/apple` (commit `2ef1ceb`)

The shell in `Sources/` is one platform-neutral source set used by both Apple targets, and the intake SwiftPM package is macOS-only, so the directory name was misleading. The directory and the package name moved to neutral names: the repository source paths are now `hosts/apple/Sources/...`, and the intake package is `TertiumHost` (its test target name is unchanged). Unchanged on purpose: the generated output directories (`.tertium/hosts/ios`, `.tertium/hosts/macos`), the manifest target keys (`ios`, `macos`), and the C ABI symbol names (`tertium_ios_*`). Living docs were updated (`hosts/apple/README.md`, `DEVELOPMENT.md`, `samples/ios-probe/README.md`, `tests/basic-catalog/checklist.md`, and the living links in `specs/iOS-Status.md`); historical evidence sections keep their old paths, as with the `M1-M5` tables. The rename also delivers the plan's deferred optional item (Phase 3): the shared shell now lives in a platform-neutral location. `cargo test --workspace` passed after the rename (80 tests, 0 failures).

### Weather sample on macOS (commit `253a27a`)

`samples/weather` now selects the `macos` target with `macos.bundleId = org.tertium.weather` (the same identifier as the iOS build; the manifest keys are separate). The first macOS build on `macvm` failed with `cannot find module or crate tertium_bridge`: the sample's bridge dependency was gated to `target_os = "ios"` only, while the generated registry include covers `target_os = "macos"`. The Phase 4 commit had updated the starter template to `cfg(any(target_os = "ios", target_os = "macos"))` but not this sample. The sample now matches the template. The iOS-only `tests/basic-catalog/ios/compiler-probe` keeps its iOS-only gate: it is a Simulator scaffold and does not select the macOS target.

Verified on `macvm` on 2026-12-18, on the renamed tree: `ttm check` passed (3 screens) and `ttm build macos` produced `** BUILD SUCCEEDED **` and `dist/macos/TertiumApp.app`:

- `plutil`: `LSMinimumSystemVersion = 14.0`, `CFBundleIdentifier = org.tertium.weather`, `CFBundleDisplayName = weather`; the app is ad-hoc signed.
- All four `tertium_ios_*` symbols are present in `Contents/MacOS/TertiumApp.debug.dylib`; `Contents/Resources` holds `tertium-drawer.json`, `control-catalogs.json`, `tertium-theme.json`, and the renderer bundles.
- Link-file emission, the Phase 4 gap, is now exercised on a real build: Weather declares `links.origin`, and with `TERTIUM_APPLE_APPLICATION_IDENTIFIER` set (a scaffold team id, `ABCDE12345.org.tertium.weather`, not a real Apple team) the build wrote `dist/macos/.well-known/apple-app-site-association` with `appIDs` matching the identifier and components `/`, `/locations/*`, `/settings`, plus `TertiumApp.entitlements` under `.tertium/hosts/macos/`. These files do not establish OS association; that check needs a signed app and a published association file.

### Desktop drawer and sheet (2026-12-17, post-relay follow-up)

The human ran the Weather app over VNC and reported two desktop UX defects, both fixed on the shared Apple shell.

**Drawer.** The macOS toolbar put the hamburger at the trailing edge because the Phase 3 seam fell back to `.automatic` (the macOS 26 SDK marks `.topBarLeading`/`.topBarTrailing` unavailable; verified against the SDK interface). The seam now uses `.navigation`, the leading-edge placement available on macOS, so the trigger leads on both platforms as on the Web. The drawer itself is no longer a floating centered sheet: on macOS the shell renders a window-level overlay mirroring the Web drawer — 40% scrim, a 320pt panel sliding in from the leading edge, the close target at the panel top, and the current route highlighted. iOS keeps its native bottom-card sheet.

**Sheet.** The human chose the native macOS modal over a Web-mirror docked overlay (see `decisions.md`). The macOS branch of the Sheet control now presents a system `.sheet` whose content opens with a header: title at the leading edge, the single dismiss target at the trailing edge, then a divider and the child. The old `.cancellationAction` toolbar slot — which macOS rendered detached at the sheet's bottom, reading as a confusing extra close button — is gone. The dismiss contract is unchanged: the button dispatches the screen's dismiss action, only the session clearing `open` closes the sheet, and `interactiveDismissDisabled` preserves the veto. The panel is 480pt wide, mirroring the Web sheet's 30rem side panel. iOS keeps its navigation-bar card sheet unchanged.

Verification on 2026-12-17: `ttm build macos` on `macvm` green (Weather, with link files); the iOS regression build (`~/ioscheck2`) green; Swift intake tests 4/4; devcontainer `cargo test --workspace` 80/0. The human confirmed the result over VNC on 2026-12-17 and signed off on the UX; see the screenshots section.

### macOS screenshots (human sign-off, 2026-12-17)

`macvm` reached a console session over VNC, and the human captured and signed off on the desktop UX on 2026-12-17. The captures — [the Chicago report](../docs/screenshots/chicago-macos.png) and [the Add sheet](../docs/screenshots/add-sheet-macos.png), saved under `docs/screenshots/` — show the generated Weather app launching and rendering the Home report with live NWS data, the hamburger at the leading edge of the title bar, and the Add sheet as a native centered modal whose header carries the title and the single Close target. The earlier defect captures (stray Close, centered drawer panel) are superseded.

The captures also answer the Phase 0 snapshot caveat: text fields render correctly in a real session (the Add sheet's Label field shows its placeholder and focus ring), so the "label not visible" issue was an `ImageRenderer` artifact, not a macOS rendering gap. The probe's own window-rendering check stays open until the probe is re-run on a console session. Remaining visual items (validation-error display, external links, menu bar, keyboard, VoiceOver, typing focus) stay open in the phase sections; the same VNC route can close them.

## Milestone status

| Phase | macOS status | Exit evidence still needed |
| --- | --- | --- |
| 0 — Renderer validation probe | Headless checks passed on `macvm`: fixture surface, binding resolution, action emission, validation update, and an offscreen snapshot. | Window rendering in a real session, typing focus, VoiceOver for Mac. |
| 1 — Decision and documentation consistency | The specs describe a native SwiftUI macOS host, and no document names Catalyst as the foundation. | None. |
| 2 — Target whitelist and manifest | Discovery accepts `macos` and validates `macos.bundleId`, and the workspace tests pass. | None. |
| 3 — Shared host shell | One shell source set compiles for both platforms, and the iOS intake tests and generated-app build pass. | Menu bar appearance and window sizing (console session). |
| 4 — macOS build generator | `ttm build macos` produced a linked, ad-hoc-signed app on Intel `macvm`, and the gate errors and host rejection are unit-tested. Link-file emission is verified on a real build (Weather, 2026-12-18). | None. |
| 5 — Generated-app verification | Headless generation and build verified on `macvm`, including the Weather sample; launch and Home rendering confirmed by the human's VNC captures (2026-12-17). | Validation display, external links, and menu bar/keyboard (the VNC route can close them). |
| 6 — Close-out | The docs record the built target, and both test lanes pass. | None. |
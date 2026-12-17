# iOS status

This document records test evidence for the iOS work in [the development plan](Plan.md). A Simulator pass does not establish signed-device support or VoiceOver behavior.

## Test environment

- QEMU macOS guest `macvm`: macOS 26.7.3 (25G342), Intel (`x86_64`), 16 GiB RAM.
- Xcode 26.2 (17C52), Swift 6.2.3, iOS 26.2 Simulator runtime (23C54).
- A new iPhone 17 completed first boot in 2 minutes 25 seconds. A native SwiftUI smoke app rendered over a Simulator session started from SSH. [Screenshot](ios-screenshots/simulator-swiftui.png).
- At 8 GiB, first boot stalled and a retry reported `Data Migration Failed`. The 16 GiB result does not isolate the cause of the earlier failure.
- The SwiftUI renderer candidate is A2UI `v0.13.0+swift` (`f30d0c1bf36cdb69e6ed3ed412c17737b7b8575f`). The renderer pin and the repository's A2UI schema pin are separate.

## M1–M5 refactor verification

The working tree based on `a051dd7` passed all four Swift core tests and the standalone renderer probe on `macvm`. All 13 generated app tests passed on the iPhone 17 Simulator:

- **Starter (4):** The [form and external Rating control](ios-screenshots/refactor-starter.png) accepted actions. Tests also checked selection, conditional fields, and the bound list.
- **Approvals (7):** Tests covered storage, foreground return, protected routes, and startup paths. A missing batch now [stops the session before a write](ios-screenshots/refactor-fault.png). This replaces the earlier draft recovery behavior.
- **Portfolio (2):** Tests covered [grid actions](ios-screenshots/refactor-holdings.png), layout changes, plot ranges, and localized validation. The localization test passed again in [dark mode with extra-extra-large text](ios-screenshots/refactor-dark.png).

The first run exposed missing action buttons in Rating and DataGrid. The Swift renderer validates each component separately. Adding catalog definitions allowed validation but did not resolve the nested label bindings. The iOS generator now expands local schema references and preserves upstream binding references. The shared catalog did not change.

On `macvm`, see `~/tertium-refactor.ZOlnz0/` for `core.log`, `Probe.xcresult`, `results/GeneratedIOS.xcresult`, and `DarkPortfolio.xcresult`. See the [test instructions](../hosts/apple/README.md) to repeat the checks.

After the plot moved into the [portfolio catalog](../samples/portfolio/src/controls.rs), both portfolio tests passed again. See `~/tertium-refactor.ZOlnz0/AppPlot.xcresult` on `macvm`.

The next three sections record results from before the refactor.

## Milestone 1 — Renderer intake

On macOS, run `swift test --package-path hosts/ios --force-resolved-versions`. Both tests passed on `macvm` at base revision `0db60e5` with the intake changes in this checkout.

The upstream parser accepted the original startup and validation update. Strict Basic Catalog processing resolved the field binding and emitted the expected action after the draft changed to `AB`. The patch changed `/status` on the same surface and left `/reference` unchanged.

The fixture-only XCUITest passed on the iPhone 17 Simulator. The shared screen rendered without changes. The test typed `AB`, tapped **Check code**, and saw the fixture error without losing the draft. See [the startup form](ios-screenshots/m1-renderer-start.png) and [the fixture update](ios-screenshots/m1-renderer-validation.png). The result bundle on `macvm` is `~/tertium-ios-intake.RatGbG/RendererProbe-label.xcresult`.

The Rust-backed XCUITest also passed. The test submitted `AB`, added `C` without tapping the field again, and got **Code accepted.** It then typed `D` without tapping the field again. Both updates kept keyboard focus and the draft. A separate test submitted with `AB` selected. Typing `C` after the error replaced both selected characters. See [the validation error](ios-screenshots/m1-rust-validation.png), [acceptance](ios-screenshots/m1-rust-accepted.png), and [selection evidence](ios-screenshots/m1-rust-selection.png). The result bundles are `~/tertium-ios-intake.RatGbG/NativeForm.xcresult` and `~/tertium-ios-intake.RatGbG/NativeFormSelectionRetry.xcresult` on `macvm`. VoiceOver speech remains open.

The Rust static library used Rust 1.100.0 and the `x86_64-apple-ios` target. A rebuild after a label-only change in the shared screen showed [the new label](ios-screenshots/m1-rust-label-rebuild.png). No host source changed. See [the test commands](../hosts/ios/README.md) to repeat the runs.

## Milestone 2 — Generated app

On `macvm`, `ttm new`, `ttm check`, and `ttm build ios` passed in a separate app directory. The generated Simulator app showed [the starter form](ios-screenshots/m2-generated-starter.png). The compiler accepts only the checked iOS controls.

Two XCUITests passed against the app produced by the CLI. The generated form used the typed Rust actions. The extended starter rendered a bound `ChildList` row, hid the tax field from the accessibility tree, restored its draft, and validated both modes. See [Personal mode](ios-screenshots/m2-tax-hidden.png) and [Business mode with the restored draft](ios-screenshots/m2-tax-restored.png). The result bundle on `macvm` is `~/tertium-ios-intake.RatGbG/GeneratedControls.xcresult`.

## Milestones 3–5 — Shared samples

- The generated approval app completed the Simulator list and storage test. It kept the [live filter draft](ios-screenshots/m3-approval-draft.png) during an asynchronous refresh and [restored a saved filter](ios-screenshots/m3-approval-filter.png) after a process relaunch. It passed the empty, retry, and delete checks. A dropped batch recovered the [live draft](ios-screenshots/m3-recovered-draft.png) without replaying the skipped save. Foreground return kept the draft. Injected quota and unavailable errors reached Rust.
- The approval app passed drawer entry, sign-in resume, and Back. See [the protected detail](ios-screenshots/m4-protected-detail.png). It denied an unknown protected record after sign-in. The test injected a startup path at the host boundary. See [access denied](ios-screenshots/m4-access-denied.png). Another test restored a saved route and confirmed that explicit paths override it. An [unknown explicit path](ios-screenshots/m4-startup-not-found.png) did not fall back to the saved route. That test passed in `~/tertium-ios-intake.RatGbG/StartupIOS.xcresult`. Link file fixtures passed in Rust, but no signed device has tested those files.
- The generated portfolio passed [narrow cards](ios-screenshots/m5-grid-cards.png), [wide columns](ios-screenshots/m5-grid-wide.png), and both row actions. A landscape retest checked that the headers, rows, and action buttons stayed within the viewport. The full-display capture replaces the clipped app-window capture. The retest bundle is `~/tertium-ios-intake.RatGbG/landscape.GCbCWc/Landscape.xcresult` on `macvm`. It updated [the performance plot and summary](ios-screenshots/m5-performance-range.png) when the date range changed. The same invalid draft stayed in the field when Rust [translated the error to German](ios-screenshots/m5-german-validation.png).
- All nine Simulator cases passed in `~/tertium-ios-intake.RatGbG/FinalIOS.xcresult`. The portfolio localization case also passed with system dark appearance and extra-extra-large text in `~/tertium-ios-intake.RatGbG/DarkPortfolio.xcresult`. See [German validation in dark mode](ios-screenshots/m5-german-dark.png).
- The Rust workspace tests and the Web sample, generated starter, approval, and portfolio suites passed in the devcontainer. The Web suites used Chromium and Firefox.

## Milestone status

| Milestone | iOS status | Exit evidence still needed |
| --- | --- | --- |
| 1 — Shared form | Swift core, fixture UI test, Rust-backed validation and selection tests, and label rebuild passed. | Manual VoiceOver check. |
| 2 — Generated starter | External build, form, bound list, and conditional section passed. Hiding reduced the layout gap and dismissed the keyboard. | Explicit hardware and VoiceOver focus fallback. |
| 3 — Async state and storage | List states, draft retention, foreground return, stop before a write after a missing batch, and storage round trips and failures passed. | Duplicate and late results, non-empty selection while a list updates, and deliberate view recreation. |
| 4 — Navigation and links | Drawer, sign-in resume, Back, startup precedence and denial, and link-file fixtures passed. | Signed-device Universal Links, live association, and browser fallback. |
| 5 — Controls, theme, and localization | External Rating, grid layouts, row actions, range changes, and localized validation in light and dark passed. | Forced appearances, hardware keyboard focus and contrast checks, and VoiceOver. |

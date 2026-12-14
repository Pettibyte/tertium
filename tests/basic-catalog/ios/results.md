# iOS baseline before the compiler and host changes

These results describe the original probe, not current support. See [generated host results](../README.md) for the current tests and commands. The original List and ChoicePicker compiler probes used incorrect Rust field types. The generated host tests now use the correct types.

Run 2026-12-14 ~10:03–10:47 UTC on `macvm`. No deadline this run. Repo revision
`cab8afa`. No production code, samples, dependencies, trust settings, or shared
installations changed. No plugin-validation bypasses this run (the run-1 app binary
was reused as-is; new builds avoided the a2ui package entirely or used SwiftPM,
which has no trust system).

## Environment

- `macvm`: builds-iMac.local, macOS 26.7.3 (25G342), Xcode 26.2 (17C52), Intel x86_64.
- Simulator: `Tertium iPhone 17 (16 GB VM)`, UDID `DD36DE92-3108-45A3-A73F-2371C0C618FC`.
  The only booted device; not reset.
- Renderer pin: A2UI `f30d0c1bf36cdb69e6ed3ed412c17737b7b8575f`.
- Compiler: `target/debug/ttm` from this checkout, run in the devcontainer on a
  disposable app at `tests/basic-catalog/ios/compiler-probe/`.

## Evidence paths

Local (this folder):

- `results.md` — this report.
- `fixtures/surface.json` — combined 18-control surface (run 1).
- `fixtures/page-top.json`, `page-mid.json`, `page-bottom.json` — split pages.
- `fixtures/page-bottom-noc.json`, `page-v1..v4.json` — bisect variants.
- `probe/RendererProbeApp.swift` — disposable probe app source (renders one surface).
- `probe/CatalogFixtureTests.swift` — SwiftPM fixture ground-truth test.
- `compiler-probe/` — disposable Tertium app: `app/index.t.json` (current variant),
  `app/index-full.json` (60-component input that panicked), `app/index.t.rs`,
  `src/lib.rs`, `Cargo.toml`, `tertium.json`, `ttm-variant-results.json`,
  `ttm-variant-results-2.json` (per-control/function compiler outcomes).
- `xcuitest/` — hostless UI-test project (`CatalogUITests.xcodeproj`, scheme,
  `Tests/CatalogInteractions.swift`). No package dependency → no plugin validation.
- `screenshots/` — all PNGs, indexed below.

VM (unique temp dir `/Users/buildserver/catalog-ios.0i7Cku/`): `build.log`,
`build2.log`, `swifttest*.log`, `uitest-*.log`, `Run1.xcresult`, `Run2.xcresult`,
`Run3.xcresult`, `out/*.png`, `out/xcuitest-shots/`, `w/hosts-ios/` (disposable
package copy), `dd/`, `dd-uitest/`, `page-*.app`, `*.json` fixture copies.

## Screenshot index

| File | Shows |
|------|-------|
| `screenshots/controls.png` | Run-1 combined surface middle: video player, audio transport, Row, Column, Card, Tabs, modal trigger, Button, bound TextFields, CheckBox, ChoicePicker radios |
| `screenshots/page-top.png` | Text + bound text, Divider, Image placeholder, Icon check, Row, Column |
| `screenshots/page-mid.png` | List template: three repeated rows with Tap buttons; Card; Tabs; Open modal |
| `screenshots/page-v2.png` | CheckBox checked, ChoicePicker radios, Slider 3, DateTimeInput chips, all five format-function outputs |
| `screenshots/page-bottom.png`, `page-bottom-noc.png`, `page-v1.png`, `page-v3.png` | Blank-render anomaly (see Findings F4) |
| `screenshots/page-v4.png` | Renderer error text: "Component 'field_age' is not reachable from 'root'" |
| `screenshots/ui-tabs-second.png` | XCUITest: after tapping Second, "Second tab content" visible |
| `screenshots/ui-modal-open.png` | XCUITest: modal sheet with Close, Modal title, Modal body content |
| `screenshots/ui-modal-after-dismiss.png` | XCUITest: surface visible again after tapping Close |
| `screenshots/ui-list-tapped.png` | XCUITest: repeated Tap buttons after row tap |
| `screenshots/probe-attachment-A.png`, `probe-attachment-B.png` | Supporting: pinned Probe.xcresult UI-test screenshots (validation-form interaction) from `~/tertium-refactor.ZOlnz0/Probe.xcresult` |

## Status matrix

Columns: **Compiler** = `ttm check` on compiler-probe (target ios, revision cab8afa).
**Render** = visible renderer output (screenshot). **Behavior** = interaction or
function-result verification (XCUITest / pinned core tests). **Host** = generated
Tertium iOS app integration. PASS/FAIL/BLOCKED/UNTESTED per item; PARTIAL where
render is verified but behavior is not, or vice versa.

| # | Item | Compiler | Render | Behavior | Host | Evidence / gap |
|---|------|----------|--------|----------|------|----------------|
| 1 | Text | PASS | PASS | PARTIAL | UNTESTED | page-top: label + bound "Ada Lovelace"; changed-text not exercised |
| 2 | Image | FAIL (unsupported ios) | PARTIAL | FAIL | UNTESTED | Frame renders; bundled terminal.png shows gray placeholder — local image did not load |
| 3 | Icon | FAIL (unsupported ios) | PASS | n/a | UNTESTED | Checkmark glyph, page-top |
| 4 | Video | FAIL (unsupported ios) | PARTIAL | UNTESTED | UNTESTED | Player chrome + play button; no local media asset to play |
| 5 | AudioPlayer | FAIL (unsupported ios) | PARTIAL | UNTESTED | UNTESTED | Transport row; no local media asset |
| 6 | Row | FAIL (unsupported ios) | PASS | n/a | UNTESTED | "Row child A  Row child B" |
| 7 | Column | PASS | PASS | n/a | UNTESTED | Vertical children, page-top |
| 8 | List | PASS (typed fixture) | PASS (template) / FAIL (fixed children) | PASS (row tap) | UNTESTED | page-mid: 3 template rows + Tap; ui-list-tapped; fixed-children form rendered empty (controls.png) |
| 9 | Card | FAIL (unsupported ios) | PASS | n/a | UNTESTED | Nested title/body |
| 10 | Tabs | FAIL (unsupported ios) | PASS | PASS | UNTESTED | ui-tabs-second: switch verified by tap |
| 11 | Modal | FAIL (unsupported ios) | PASS | PASS | UNTESTED | ui-modal-open + ui-modal-after-dismiss: open and Close both verified |
| 12 | Divider | FAIL (unsupported ios) | PASS | n/a | UNTESTED | page-top hairline |
| 13 | Button | PASS | PASS | PARTIAL | UNTESTED | Render OK; payload emission mechanism proven by pinned core test (ValidationFormTests), catalog-fixture payload not captured |
| 14 | TextField | PASS | PASS | PASS | UNTESTED | Bound values visible; ui edit test typed " Grace" into first field |
| 15 | CheckBox | FAIL (unsupported ios) | PASS | PASS | UNTESTED | ui checkbox tap flipped value; NOT exposed as .checkBox AX trait (a11y gap) |
| 16 | ChoicePicker | PASS (typed fixture) | PASS | UNTESTED | UNTESTED | Radios render; options exposed as labeled Buttons (good a11y names) but AX scroll-to-visible fails (kAXErrorCannotComplete), selection unverified |
| 17 | Slider | FAIL (unsupported ios) | PASS | UNTESTED | UNTESTED | Track + value 3 visible; drag untested |
| 18 | DateTimeInput | FAIL (unsupported ios) | PASS | UNTESTED | UNTESTED | Chips "Jun 15, 2026" / "3:30 AM"; picker untested |

| Function | Compiler | Render | Behavior | Host | Evidence / gap |
|----------|----------|--------|----------|------|----------------|
| required | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | Attached to field_name; strict processing accepts; error display not verified |
| regex | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | Same |
| length | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | Same |
| numeric | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | field_age check |
| email | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | field_email check |
| formatString | BLOCKED (panic) | PASS | PASS | UNTESTED | page-v2: "formatString: Ada (3)" |
| formatNumber | BLOCKED (panic) | PASS | PASS | UNTESTED | page-v2: "1,234.50" |
| formatCurrency | BLOCKED (panic) | PASS | PASS | UNTESTED | page-v2: "$1,234.50" |
| formatDate | BLOCKED (panic) | PASS | PASS | UNTESTED | page-v2: "2026-06-15 10:30" |
| pluralize | BLOCKED (panic) | PASS | PASS | UNTESTED | page-v2: "items" for 3 |
| openUrl | BLOCKED (panic) | UNTESTED | BLOCKED | UNTESTED | Needs user gesture + safe intercepted HTTPS destination |
| and | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | field_age check; strict processing accepts |
| or | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | field_city check; strict processing accepts; not visibly rendered |
| not | BLOCKED (panic) | PARTIAL | PARTIAL | UNTESTED | Inside and(...) check |

Compiler follow-up: **6 accepted, 12 gated**. The renderer screenshots cover all 18 components, but do not demonstrate every interaction. Five interaction checks passed: List tap, Tabs, Modal, TextField, and CheckBox. Five formatting functions produced visible results. This probe did not run the generated app. The separate generated starter tests exercise a subset of controls.

## Findings

- **F1 Compiler function panic**: The follow-up run reproduced exit 101 for `formatNumber`, `required`, and an `openUrl` action. The schema resolver reported `PointerToNowhere /functions/required` even for the other calls. This blocks function verification through Tertium. It does not prove that each function implementation failed.
- **F2 Compiler iOS control gate**: The original List and ChoicePicker rejections were fixture errors, not support restrictions. To reproduce the successful check, use the Web fixture with `targets: ["ios"]` and an iOS bundle ID. Remove the Row demo and CheckBox. Change the List row container to Column. Keep `rows: Vec<Row>` with a `label` field and `size: Vec<String>`. This compiles Text, Column, Button, TextField, List, and ChoicePicker together.
- **F3 Compiler schema notes**: page JSON must not carry `dataModel` (Rust supplies
  the model); Button `action` context must match the handler signature
  ("missing field \"_name\"").
- **F4 Blank-render anomaly**: page-bottom/v1/v3 surfaces process cleanly under the
  pinned strict renderer (`swifttest5.log`: "processed; root children: N") yet the
  probe app rendered blank. Other groupings rendered. Root cause not isolated.
- **F5 List fixed children** render empty; the template form renders repeated rows.
- **F6 Image local load**: bundled relative `terminal.png` shows a placeholder;
  local image loading unverified.
- **F7 Strict-mode coupling**: one invalid component (e.g. Button without `action`,
  unreachable id) kills the whole surface (page-mid first attempt; page-v4 error text).
- **F8 Accessibility gaps**: CheckBox not exposed as `.checkBox` trait; ChoicePicker
  options are Buttons with readable labels; surface scroll does not support AX
  scroll-to-visible (kAXErrorCannotComplete), which blocked ChoicePicker/Slider
  interaction tests.

## Supporting evidence (pinned tests)

- `swift test --package-path hosts/ios` equivalent on the disposable copy
  (`w/hosts-ios`): all four `ValidationFormTests` PASS at cab8afa
  (`swifttest5.log`): exact fixture decode, binding resolution + action emission
  before patch, draft retention across session, fault stops before effects.
  This is upstream-renderer + intake evidence, not a Tertium generated-app pass.
- `Probe.xcresult` attachments exported to `out/xcuitest-shots` and copied as
  `probe-attachment-A/B.png` (validation-form interaction from the pinned probe).

## Remaining gaps

1. Host integration: no `ttm build ios` / generated-app run attempted.
2. ChoicePicker selection, Slider drag, DateTimeInput picker: blocked by AX scroll
   limitation; need manual taps or an XCUITest-friendly scroll.
3. Image local load, Video/Audio playback: need real local media assets.
4. openUrl gesture interception.
5. F4 blank-render anomaly root cause.
6. Compiler F1 panic and F2 gate need upstream fixes before compiler acceptance is
   possible for most catalog surface area.

## Simulator availability

The booted simulator `DD36DE92-3108-45A3-A73F-2371C0C618FC` is free after this run.
The installed app is `page-orig` (combined fixture); reinstall with
`xcrun simctl install <UDID> <path>` from the VM temp dir as needed.
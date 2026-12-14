# Web baseline before the compiler and host changes

These results describe the original probe, not current support. See [generated host results](../README.md) for the current tests and commands.

Revision: `cab8afa03d85f64b9d38c75c24d86ac8eff4aed3` (pinned checkout).
Catalog: `vendor/a2ui/catalogs/basic/v1/catalog.json` (18 components, 14 functions).
This report distinguishes the generated host from a direct renderer probe. The follow-up run used the working tree with the initialization, theme, and Sheet changes.

## Environment

| Tool | Version |
| --- | --- |
| node | v22.23.5 |
| ttm (compiler CLI) | `target/debug/ttm` built from this revision |
| @a2ui/react / @a2ui/web_core | 0.17.0 (pinned in `hosts/web/package.json`) |
| @playwright/test | 1.65.1, Chromium 159.0.8154.6 |
| vite | 7.3.8 |

## How to reproduce

From a clean checkout (only this folder plus the repository itself):

```sh
node tests/basic-catalog/web/checklist.mjs
```

The runner builds everything it needs, in order:

1. `build-fixture.sh` installs `hosts/web` npm dependencies if absent, ensures a
   Chromium build is available, builds `target/debug/ttm`, then assembles
   the disposable `scratch/app` from `ttm new` plus the tracked
   `fixture/` sources and runs `ttm check` + `ttm build web`.
2. `checklist.mjs` serves the fixture build (`vite preview`) and the probe
   (`vite dev`), drives Chromium, asserts every item, and writes the screenshots.

First run needs network for `npm ci` and cargo dependency downloads; later runs
reuse caches. Override the fixture location with `BC_APP` if desired.

Tracked files: `fixture/` (Track A screen and page sources), `probe/` (Track B page;
`probe.png` is the 8-byte-pixel local image fixture), `checklist.mjs`,
`build-fixture.sh`, `results.md`, `evidence/`, `screenshots/`. Everything else
(`scratch/`, `node_modules` symlinks, `probe/.vite/`) is generated and gitignored.
Playback media is not committed: the probe records it in the browser at load time.

## Two tracks

- **Track A (Tertium pipeline):** the compiler accepted the fixture (`ttm check`), the
  web build ran, and Playwright drove the real generated app. This is a Tertium pass.
- **Track B (upstream probe):** the compiler **rejects** 10 of the 18 components for
  target web (see `evidence/compiler-rejection-image.txt`:
  `component "blocked_image": Image is not supported for target web`) and **panics**
  on tested `@call` examples (see `evidence/compiler-rejection-call.txt`, exit 101:
  jsonschema `PointerToNowhere { pointer: "/functions/required" }`). Per the checklist
  these were probed directly against the pinned `@a2ui` packages in `probe/`.
  **These are upstream-only results, not Tertium passes.**

The web support gate (`crates/tertium-compiler/support/renderers.json`) verifies only
8 components: Button, CheckBox, ChoicePicker, Column, List, Row, Text, TextField.

## Components (18)

Compiler acceptance and renderer behavior are recorded separately, as required.

| # | Component | Compiler acceptance | Renderer behavior (Track A = Tertium, Track B = upstream-only) | Status | Evidence |
| --- | --- | --- | --- | --- | --- |
| 1 | Text | accepted | Track A: initial "Initial label", bound update to "Submitted: Grace" | PASS | screenshots/tertium-controls-*.png |
| 2 | Image | **rejected** (`Image is not supported for target web`) | Track B: local `probe.png` loads (naturalWidth > 0) | BLOCKED (Tertium) / upstream PASS | evidence/compiler-rejection-image.txt; probe-final.png |
| 3 | Icon | **rejected** | Track B: named glyph element `i.a2ui-icon` renders; note the Material Icons font is not bundled offline, so the ligature shows as text | BLOCKED (Tertium) / upstream PARTIAL | probe-final.png |
| 4 | Video | **rejected** | Track B: `<video>` plays a browser-recorded WebM (MediaRecorder + canvas.captureStream, VP8); `currentTime` advances past 0.1 s and `error` stays null | BLOCKED (Tertium) / upstream PASS (playback verified) | checklist.mjs playback block; probe-final.png |
| 5 | AudioPlayer | **rejected** | Track B: `<audio>` plays a browser-recorded Opus WebM (AudioContext oscillator + MediaRecorder); `currentTime` advances past 0.1 s and `error` stays null | BLOCKED (Tertium) / upstream PASS (playback verified) | checklist.mjs playback block; probe-final.png |
| 6 | Row | accepted | Track A: "Row A"/"Row B" side by side | PASS | tertium-controls-initial.png |
| 7 | Column | accepted | Track A: children stack vertically in order (y-order assertion) | PASS | tertium-controls-initial.png |
| 8 | List | accepted | Track A: two repeated rows from `/rows`; row action removes exactly `r1` | PASS | tertium-controls-*.png |
| 9 | Card | **rejected** | Track B: nested child "Card child text" renders | BLOCKED (Tertium) / upstream PASS | probe-final.png |
| 10 | Tabs | **rejected** | Track B: switching to "Tab two" reveals "Tab B content" | BLOCKED (Tertium) / upstream PASS | probe-tabs-and-controls.png |
| 11 | Modal | **rejected** | Track B: trigger opens "Modal content", Escape dismisses | BLOCKED (Tertium) / upstream PASS | probe-modal-open.png |
| 12 | Divider | **rejected** | Track B: `hr`/separator renders | BLOCKED (Tertium) / upstream PASS | probe-final.png |
| 13 | Button | accepted | Track A: event payload reaches handler (`Submitted: Grace`, `subscribe=true size=["l"]`) | PASS | tertium-controls-after-update.png |
| 14 | TextField | accepted | Track A: edit "Ada"→"Grace" bound through the model | PASS | tertium-controls-after-update.png |
| 15 | CheckBox | accepted | Track A: toggle checked, bound | PASS | tertium-controls-after-update.png |
| 16 | ChoicePicker | accepted | Track A: Small→Large selection, bound via payload | PASS | tertium-controls-after-update.png |
| 17 | Slider | **rejected** | Track B: range 0–100, initial 40, fill to 70 reflected | BLOCKED (Tertium) / upstream PASS | probe-final.png |
| 18 | DateTimeInput | **rejected** | Track B: date input shows bound `2025-01-15` from `/when`; editing not tested | BLOCKED (Tertium) / upstream PARTIAL | probe-final.png |

Counts: 8 PASS through the Tertium pipeline; 10 BLOCKED by the compiler for target web
(8 upstream checks passed, including Video and AudioPlayer playback; Icon and DateTimeInput have partial evidence).

## Functions (14)

The compiler **panics** (exit 101) on tested `@call` values. Schema validation can panic before `unsupported_call` in `crates/tertium-compiler/src/walker.rs` can reject a `functionCall` action.
Every function below is therefore **BLOCKED in Tertium** and verified **upstream only**
via `probe/main.tsx` (`evidence/compiler-rejection-call.txt`).

| # | Function | Representative result (upstream) | Boundary / note | Status |
| --- | --- | --- | --- | --- |
| 1 | required | empty Alpha → "Alpha is required." | blocking check on empty value | BLOCKED (Tertium) / upstream PASS |
| 2 | regex | "abc" → "Uppercase letters only."; "ABC" clears | pattern `^[A-Z]+$` | BLOCKED (Tertium) / upstream PASS |
| 3 | length | "12345" → "Length must be 2 to 4."; "12" clears | min 2 / max 4 | BLOCKED (Tertium) / upstream PASS |
| 4 | numeric | negative number rejected | upstream **requires** `min` or `max` (discovered while probing); tested with `min: 0` | BLOCKED (Tertium) / upstream PASS |
| 5 | email | "not-an-email" → "Enter a valid email."; valid clears | | BLOCKED (Tertium) / upstream PASS |
| 6 | formatString | "Count: 3" | `${/count}` interpolation | BLOCKED (Tertium) / upstream PASS |
| 7 | formatNumber | "3.0" | `decimals: 1` | BLOCKED (Tertium) / upstream PASS |
| 8 | formatCurrency | "$3.00" | requires `currency` arg (discovered while probing) | BLOCKED (Tertium) / upstream PASS |
| 9 | formatDate | "2025-01-15" | format `yyyy-MM-dd` | BLOCKED (Tertium) / upstream PASS |
| 10 | pluralize | 3 → "items", 1 → "item" | returns the category string only | BLOCKED (Tertium) / upstream PASS |
| 11 | openUrl | user gesture opened intercepted `https://example.com/basic-catalog-probe` | destination intercepted locally, never hit the network | BLOCKED (Tertium) / upstream PASS |
| 12 | and | `true` | `[true, true]` | BLOCKED (Tertium) / upstream PASS |
| 13 | or | `true` | `[false, true]` | BLOCKED (Tertium) / upstream PASS |
| 14 | not | `true` | negates `false` | BLOCKED (Tertium) / upstream PASS |

Counts: 0 PASS through the Tertium pipeline; 14 BLOCKED by the compiler, 14 PASS upstream.

## Screenshot index

| File | Shows |
| --- | --- |
| screenshots/tertium-controls-initial.png | Track A initial render: Column, Text, Row, List, TextField, CheckBox, ChoicePicker, Button |
| screenshots/tertium-controls-after-update.png | Track A after edit + Submit: bound text changed, status line |
| screenshots/probe-final.png | Track B full page: Image, Icon, Video, AudioPlayer, Card, Divider, Slider, DateTimeInput, function texts, openUrl button |
| screenshots/probe-tabs-and-controls.png | Track B Tabs state after switching to "Tab two" |
| screenshots/probe-modal-open.png | Track B Modal open (viewport shot) |

## Open gaps

- The compiler `@call` panic (exit 101) is a compiler bug, not a clean rejection; it
  was not worked around, per the checklist.
- Icon glyphs render as the named ligature element; the Material Icons font is not
  bundled offline, so the glyph shows as text in this environment.
- Track B results are upstream-only. No unsupported Tertium integration is marked PASS.
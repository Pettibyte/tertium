# Basic Catalog verification checklist

Read `DEVELOPMENT.md` first. Use the pinned checkout and `vendor/a2ui/catalogs/basic/v1/catalog.json`. Do not change support policy, dependencies, existing code, or samples. Work only under `tests/basic-catalog/web/` or `tests/basic-catalog/ios/`, as assigned. Use disposable copies for probes that need other paths. Never copy `.mac`, secrets, or build trees to the VM.

## Evidence

Create `results.md` in your assigned folder. Include the revision, tool versions, commands, repeatable test sources, and a row for every item below. Record separately: compiler acceptance, actual renderer behavior, and generated host integration. Mark each PASS, FAIL, BLOCKED, or UNTESTED. Give evidence paths and the exact reason for gaps. A source file, schema, or screenshot alone cannot prove interaction. Do not call upstream-only tests Tertium passes. Do not edit the compiler to get a pass.

- Use a labeled fixture for each control. Check the initial render and a bound update where applicable. Confirm actions, edits, selection, and accessible names where applicable. Inspect errors and verify visible output. Test repeated children and nested content. Use local media, not live services.
- For each function, check a representative result and boundary case. Test `openUrl` with a user gesture and a safe intercepted HTTPS destination. Distinguish compiler rejection from renderer failure.
- Save PNGs covering each rendered control. Group controls when all are legible. Capture open tabs, choices, and modal states separately. Index images in the report. Do not commit build output, dependencies, or raw result bundles.

## Components (18)

- [ ] Text: label and changed text
- [ ] Image: local image loads
- [ ] Icon: named glyph
- [ ] Video: playback
- [ ] AudioPlayer: playback
- [ ] Row: horizontal children
- [ ] Column: vertical children
- [ ] List: repeated rows and row action
- [ ] Card: nested child
- [ ] Tabs: switch active content
- [ ] Modal: trigger and user dismissal
- [ ] Divider: visible separation
- [ ] Button: event payload
- [ ] TextField: edit and binding
- [ ] CheckBox: toggle and binding
- [ ] ChoicePicker: selection and binding
- [ ] Slider: range and binding
- [ ] DateTimeInput: date/time selection and binding

## Functions (14)

- [ ] required
- [ ] regex
- [ ] length
- [ ] numeric
- [ ] email
- [ ] formatString
- [ ] formatNumber
- [ ] formatCurrency
- [ ] formatDate
- [ ] pluralize
- [ ] openUrl
- [ ] and
- [ ] or
- [ ] not

## Screenshot commands

Web: follow `hosts/web/tests/portfolio.mjs` and use installed Playwright from `hosts/web`. After assertions, run `await page.screenshot({ path: '.../web/screenshots/controls.png', fullPage: true })`. Check that images have loaded. Open overlays may need a viewport screenshot.

iOS: read `hosts/ios/README.md`. Use `ssh macvm` from the devcontainer. On the Mac use `export PATH="$HOME/.cargo/bin:$PATH"`. Use a unique temporary directory and the already booted simulator. Find its ID with `xcrun simctl list devices booted`. While the fixture is visible, run `xcrun simctl io "$UDID" screenshot "$OUT/controls.png"`. Alternatively retain XCUITest screenshot attachments and run `xcrun xcresulttool export attachments --path "$RESULT_PATH" --output-path "$OUT/screenshots"`. Copy only evidence back with `scp`. Do not reset devices, alter trust settings, or change shared installations.

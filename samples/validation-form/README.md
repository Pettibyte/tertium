# Validation form

The [Web example](../../README.md#run-the-milestone-1-web-example) uses the same generated route as a fresh starter. `app/index.t.json` defines the screen. `app/index.t.rs` initializes the model and validates submitted text. `fixtures/surface.json` keeps the original JSON seed for renderer intake only.

The [React adapter](../../hosts/web/src/react/host.tsx) opens the bundled screen with the upstream React renderer. On submit, the adapter passes the current value to the Tertium app session through WASM. The adapter applies the returned `/status` patch. The renderer keeps the typed text and focus.

## Checks

- From this directory, run `ttm check` before `cargo test --locked`. The tests cover the generated factory, validation, changed fields, and rejection of invalid actions.
- Chromium and Firefox tests check the field and button names, the live-region markup, and input and focus after each update.
- Manual screen reader verification remains open. With a screen reader on, submit `AB`. Check that it announces **Enter at least three characters.** Then add `C` and submit again. Check that it announces **Code accepted.**

To build static files, run `npm --prefix hosts/web run build` from the repository root. The files are in `samples/validation-form/dist/web/`.

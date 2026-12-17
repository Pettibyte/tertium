# macOS renderer probe

`MacOSProbe` sends the shared wire fixtures in `tests/session/fixtures/` to the
pinned A2UI SwiftUI renderer on macOS. It does not use the Rust session and it
does not ship in generated apps. It is the first milestone of the
[macOS app target plan](../../specs/macos-app-target.md): if the renderer
misbehaves on macOS, that is a renderer decision, not a generator problem.

The probe mirrors `samples/ios-probe` but is a plain SwiftPM executable, so it
needs no Xcode project. Fixtures are read from the checkout via the compile-time
source path instead of an app bundle.

## Run the headless check

`MacOSProbe --check` runs the same fixture pipeline without a window: it creates
the surface from `surface.json`, confirms the bound data model resolves, triggers
the submit action the way the button does and compares the emitted action with
`action.json`, and applies `validation-update.json`. Each step prints PASS or
FAIL and the process exits nonzero on any failure. Use it where no window server
session exists, such as a headless VM over SSH:

```sh
swift build --package-path samples/macos-probe --configuration release
samples/macos-probe/.build/release/MacOSProbe --check
```

The headless check does not cover window rendering, focus while typing, or
VoiceOver; those remain manual checks in the GUI mode below. `--snapshot <path>`
writes an offscreen `ImageRenderer` PNG of the rendered surface for evidence
capture without a window.

## Run the probe

On a Mac (the `macvm` QEMU guest works), from the repository root:

```sh
swift build --package-path samples/macos-probe --configuration release
.build/release/MacOSProbe   # or: swift run --package-path samples/macos-probe
```

A GUI app launched over plain SSH may not reach the window server. Launch it in
the guest's console session instead, for example with
`launchctl asuser <uid> open` or by running it inside a screen sharing session.
The window shows the rendered form. Type in the text field, submit, and check:

- The Basic Catalog controls render.
- Typing updates the bound value without losing focus.
- Submitting emits the expected action, and the renderer applies the
  validation-update fixture. An invalid message fails the probe visibly
  instead of disappearing, because the probe runs in strict validation mode.

Capture the window with `screencapture` for the status record in
`specs/macos-status.md`. VoiceOver focus behavior is a manual check; record it
as open if not exercised.

The probe and its results do not ship in generated apps. See
[macOS status](../../specs/macos-status.md) for results.
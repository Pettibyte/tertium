# Tertium

Tertium v1 will build DOM interfaces on Web and native interfaces on Android and iOS from shared A2UI screens and one Rust app. The development CLI builds and previews Web apps. It also builds iOS Simulator apps on a Mac with Xcode. Android is blocked on A2UI release 1.0.0 (currently at 1.0.0-alpha03 as of December 2026).

## Start here

1. Read [Tertium v1 design](docs/Tertium-Design.md) for scope and release criteria.
2. Read [Getting started](docs/user/getting-started.md) and [Create your first page](docs/user/pages.md) for the proposed developer experience. The [user guides](docs/user/) describe draft CLI commands and APIs, not features you can use today.
3. Read [The session boundary](docs/Multi-Language.md#the-boundary-a-session-contract-not-a-shared-abi) for the split between Rust and the host. Tertium v1 supports only Rust for app logic. Prototype references in that document are historical.
4. Read the [v1 development plan](docs/Plan.md) for the build sequence and release checks. Start with the [shared validation form](docs/Plan.md#milestone-1-shared-validation-form).

## High Level Architecture

Build your screens in `.t.json` A2UI layout paired with a `.t.rs` Rust controller logic. 
The `ttm` compiler, with `tertium.json` in your project root, validates UI+Rust together; generates 2-way data bindings; builds web and iOS apps (Android* waiting on A2UI 1.0 release); and integrates any custom controls. 
A session with the OS-specific host bridges your controller to the UI. This is the required runtime component. 
A2UI provides validation, accessibility, and a standard control library. 

```
   Application
        A2UI screens + Rust controllers
                    │
             Tertium compiler
                    │
               Rust session
                    │
       ┌────────────┴────┬────────────────────┐
       │                 │                    │
    Web host          iOS host         Android host*
       │                 │                    │
   React A2UI       SwiftUI A2UI     Jetpack Compose A2UI
       │                 │                    │
      DOM          Native controls      Native controls
```


## Try the development CLI

In the [devcontainer](.devcontainer/README.md), install the CLI from the Tertium checkout. Then create the app in a separate directory:

```sh
cargo install --locked --path crates/tertium-cli
mkdir -p /tmp/tertium-apps
cd /tmp/tertium-apps
ttm new my-app
cd my-app
ttm check
ttm build web
ttm dev web
```

The app references the local checkout. `build web` writes static files to `dist/web/`. `dev web` serves the app on port `3000`. A valid label edit refreshes preview without rebuilding WASM. Keep generated files under `.tertium/` out of source control.

## Run the Milestone 1 Web example

From the repository root in the [devcontainer](.devcontainer/README.md), run:

```sh
npm --prefix hosts/web ci
npm --prefix hosts/web run dev
```

Open `http://localhost:3000`. Enter `AB` and select **Check code**. The error appears without clearing the field. Add `C` and submit again. The status changes to **Code accepted.**

Run `cargo test --workspace --locked` for the Rust tests. Run `npm --prefix hosts/web test` to build the example and test it in Chromium and Firefox. The [sample notes](samples/validation-form/README.md) explain the wiring and the remaining accessibility check.


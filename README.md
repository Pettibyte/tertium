# Tertium

Tertium is a write-once, run-everywhere UI framework. It uses [A2UI](https://www.a2ui.org) as a declarative UI markup language with Rust code-behind. Compiles to WASM on web and real native to native targets. In all cases, uses the platform's native controls, including DOM on web. Tertium is intentionally not pixel-perfect; it describes reflowable UIs that fit the platform natively. Tertium provides a compiler to automate the boilerplate, validates UI-to-codebehind, and adds two-way databinding. 

## Status

Pre-alpha. Tertium works! The weather sample is a legitimate application that hits a real API, uses local storage, localization, and proves the patterns. iOS, Web, and macOS work great. See screenshots of the weather [iOS app](docs/screenshots/seattle-ios.png), [web app](docs/screenshots/ny-web.png), and [macOS app](docs/screenshots/chicago-macos.png). Windows also runs the weather sample, through the OpenClaw WinUI 3 renderer consumed in place as a preview; the [Windows target plan](specs/windows-target-v2.md) records how and [windows-status.md](specs/windows-status.md) the evidence. The Windows preview covers one x64 machine. It does not include packaging or ARM64.

### Next Steps 
- Android blocked on A2UI 1.0.0 release (currently at 1.0.0-alpha03 as of December 2026).
- Need to publish the crate so consumers don't need to clone this repo. 
- Theme/styling needs work (limited to light/dark, primary and secondary colors). 
- Extract the [Windows WinUI 3 A2UI renderer from OpenClaw](https://github.com/openclaw/openclaw-windows-node/tree/main/src/OpenClaw.Tray.WinUI/A2UI) for independent distribution. The preview already supports A2UI 1.0.

## Start here

1. [Read the docs](https://pettibyte.github.io/tertium) for v0.1 pre-alpha
2. [Look over the Weather app sample](samples/weather/) which runs on web, iOS, macOS, and Windows (first pass). 
3. [Read the manifesto for motivation and inspiration](https://pettibyte.github.io/tertium/Manifesto.html)
4. Read [Tertium v1 design](specs/Tertium-Design.md) for scope and release criteria.
5. Read the [v1 development plan](specs/Plan.md) for the build sequence and release checks. 

## High Level Architecture

Build your screens in `.t.json` A2UI layout paired with a `.t.rs` Rust controller logic. 
The `ttm` compiler, with `tertium.json` in your project root, validates UI+Rust together; generates 2-way data bindings; builds web, iOS, and macOS apps (Android* waiting on A2UI 1.0 release); and integrates any custom controls. 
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
    Web host     iOS/macOS host         Android host (coming soon)*
       │                 │                    │
   React A2UI       SwiftUI A2UI     Jetpack Compose A2UI
       │                 │                    │
      DOM          Native controls      Native controls
```


## Hello World Example

From the Tertium checkout, install the development CLI and create a counter app outside the repository. Use the [devcontainer](.devcontainer/README.md) for Web development or a Mac with Xcode for iOS and macOS. The generated project references your local checkout.

```sh
cargo install --locked --path crates/tertium-compiler
mkdir -p /tmp/tertium-apps
cd /tmp/tertium-apps
ttm new hello-world
cd hello-world
```

### Define the screen

Replace `app/index.t.json` with this screen. The label reads `/count` from the page model. `formatNumber` converts the number to text. The button sends the `increment` event to Rust.

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "counter",
    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
    "components": [
      { "id": "root", "component": "Column", "children": ["value", "add"] },
      {
        "id": "value",
        "component": "Text",
        "text": { "@call": "formatNumber", "args": { "value": { "@path": "/count" }, "decimals": 0 } },
        "@accessibility": { "live": "polite" }
      },
      {
        "id": "add",
        "component": "Button",
        "variant": "primary",
        "child": "add_label",
        "action": { "event": { "name": "increment" } }
      },
      { "id": "add_label", "component": "Text", "text": "Add one" }
    ]
  }
}
```

### Handle the button press

Replace `app/index.t.rs` with this controller. `Default` starts the count at zero. Each press calls `increment`, and `ctx.update` sends the changed value to the screen.

```rust
//! Counter page: show how one action updates a bound label.
use tertium::{ActionContext, PageAccess, PageModel};

#[derive(Clone, Default, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    count: u32,
}

impl Model {
    /// Add one without wrapping back to zero at the upper limit.
    fn add_one(&mut self) {
        self.count = self.count.saturating_add(1);
    }
}

struct Counter;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl Counter {
    /// Handle the button's `increment` event.
    fn increment(ctx: ActionContext<Model>) {
        ctx.update(Model::add_one);
    }
}
```

### Choose the targets and button color

Replace `tertium.json` with this configuration. Change `primary` to set the button background and `onPrimary` to set its text color. This example uses the light [theme](docs/themes.md) on every target.

```json
{
  "name": "hello-world",
  "targets": ["web", "ios", "macos"],
  "ios": { "bundleId": "org.example.helloworld" },
  "macos": { "bundleId": "org.example.helloworld" },
  "theme": {
    "mode": "light",
    "light": { "primary": "#2455A4", "onPrimary": "#FFFFFF" }
  }
}
```

### Check, build, and view on the Web

From `hello-world/`, run:

```sh
ttm check
ttm build web
ttm dev web
```

Open the local URL that `ttm` prints. Select **Add one** twice. The label should change from `0` to `1`, then to `2`. Press `Ctrl+C` to stop the server. The static build is in `dist/web/`.

### Build and view in iOS Simulator

On a Mac with Xcode and an installed iOS Simulator runtime, open the project directory. Install the Rust simulator target for your Mac. On Intel Macs, substitute `x86_64-apple-ios` for `aarch64-apple-ios-sim`.

```sh
rustup target add aarch64-apple-ios-sim
ttm check
ttm build ios
open -a Simulator
```

In Simulator, start one iPhone and wait for its Home Screen. Install and launch the app from the same terminal:

```sh
xcrun simctl install booted dist/ios/TertiumApp.app
xcrun simctl launch booted org.example.helloworld
```

Tap **Add one** to verify the same counter on iOS. To test the counter without a simulator, see [Testing](docs/testing.md).

### Build and run on macOS

On a Mac with Xcode, open the project directory and run:

```sh
ttm check
ttm build macos
open dist/macos/TertiumApp.app
```

Select **Add one** to verify the same counter on macOS. The build uses an ad-hoc signature, so you do not need a developer account. See [Build and deploy](docs/build-and-deploy.md) for the manifest gates and the deployment details.

## Control Library

Tertium supports all A2UI controls in the Basic Catalog. Additionally, Tertium ships with a small control library: 

- VisibilityContainer for showing/hiding child controls at runtime.
- DataGrid for binding two-dimensional data to a responsive card or table UI.
- Sheet for a responsive side sheet/bottom sheet control.
- (Planned) FlexBox, a container that flows in one direction (horizontal or vertical) with wrapping. 

To add your own, read [custom controls](docs/user/custom-controls.md).
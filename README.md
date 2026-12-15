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
    Web host          iOS host         Android host (coming soon)*
       │                 │                    │
   React A2UI       SwiftUI A2UI     Jetpack Compose A2UI
       │                 │                    │
      DOM          Native controls      Native controls
```


## Hello World Example

From the Tertium checkout, install the development CLI and create a counter app outside the repository. Use the [devcontainer](.devcontainer/README.md) for Web development or a Mac with Xcode for iOS. The generated project references your local checkout.

```sh
cargo install --locked --path crates/tertium-cli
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

Replace `tertium.json` with this configuration. Change `primary` to set the button background and `onPrimary` to set its text color. This example uses the light [theme](docs/user/themes.md) on both platforms.

```json
{
  "name": "hello-world",
  "targets": ["web", "ios"],
  "ios": { "bundleId": "org.example.helloworld" },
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

Tap **Add one** to verify the same counter on iOS. To test the counter without a simulator, see [Testing](docs/user/testing.md).

## Control Library

Tertium supports all A2UI controls in the Basic Catalog. Additionally, Tertium ships with a small control library: 

- VisibilityContainer for showing/hiding child controls at runtime.
- DataGrid for binding two-dimensional data to a responsive card or table UI.
- Sheet for a responsive side sheet/bottom sheet control.
- (Planned) FlexBox, a container that flows in one direction (horizontal or vertical) with wrapping. 

To add your own, read [custom controls](docs/user/custom-controls.md).
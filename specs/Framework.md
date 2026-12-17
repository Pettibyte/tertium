# Tertium UI: The Third Way UI Framework 

“Build forms and record-heavy apps with native controls on iOS and Android, real DOM on the Web, and no platform screen code.”

Tertium is an UI framework that uses A2UI https://a2ui.org/ and Rust to build iOS, Android, macOS and Web apps (Windows and Linux planned). It uses real native code with platform-native controls on native operating systems, and WASM with real DOM on the web. macOS is a native SwiftUI host, not Mac Catalyst; see the [macOS app target plan](macos-app-target.md). (Tertium is Latin for *the third option*, a nod to our manifesto's third way.) 

## Tenets

These tenets define our priorities - an either/or so that we can resolve tension in requirements. 

1. Write once, run anywhere. Define each screen once in A2UI, and its supporting code in Rust. Use familiar terms like "index" and patterns for defining parameter passing.
2. Convention over config. Solution layout defines app routes and where custom controls live.
3. Platform-native UI, not pixel perfect. Tertium describes reflowable app layouts that work reliably on every supported platform, but they do not look identical. Rather: they look platform native and *behave* identically.
4. Global and accessible. Localization and accessibility are first-class concepts for meeting all of your user's needs.
5. Suitable for many apps, but not all apps. Tertium does not support every possible thing every app can do, it is intentionally constrained.
6. Keep the A2UI Basic Catalog unchanged. `Row` stays horizontal and `Column` stays vertical. Tertium adds adaptive layout behavior through custom catalog controls, not by changing standard controls.
7. Strongly type everywhere practicable. Compiler errors are always better than runtime errors.

## Design choices
- Use the A2UI catalog and upstream renderers for standard controls. For each Tertium target, test the supported catalog against pinned renderer versions.
- Generate platform projects at build time. App authors do not write or edit React, Compose, or SwiftUI screens. Custom control renderers are the only exception for platform UI code. A custom control must support every app target. If a control lacks support, the build reports the screen, control, and target.
- Define one `DataGrid` with shared fields and actions. Its Web and mobile renderers choose a table or cards based on available width. The layout choice stays inside the control. The app author declares neither view separately.
- Provide a default routing and navigation experience. Borrow from popular app & web frameworks including but not limited to Expo.
- Unified platform API, starting with local storage and notifications. We don't support IMU, cameras, location, or any other native features at launch.
- We have a design document for supporting multiple languages (Rust followed by Kotlin). Kotlin is out of scope, but we want to design our Rust solution in a way that is mindful of being swapped out for Kotlin. That means clean interfaces between the host language and the UI layer.

## What to build
- A way to initialize a solution (node or rust?) with defined path convention for screens, components, etc.
- A manifest (e.g. `tertium.json`) that defines platform build tagets and other app setup concerns. 
- A way to specify the UI of a given screen in A2UI json.
- A way to validate that the UI databinds correctly to the Rust backend (strongly typed, probably compile-time).
- Build solution (require devcontainer).
- Component extensibility pattern.
- App layout and navigation pattern (hamburger menu/drawer to start; bottom navigation to follow).
- Platform API: Start with key-value storage and notifications. App code owns sync and conflict resolution.
- Platform API roadmap: Evaluate IndexedDB for queryable storage on Web. Location, IMU, and file upload are also on the roadmap. Camera and microphone access are out of scope.
- Themes: light, dark, brand colors.
- Icons: A2UI already solves?
- WinUI 3 for native Windows apps.

## Constraints: When to choose Tertium
- Tertium is for:
  - Apps utilizing mostly text and images.
  - For charts, generate an image (maybe even an interactive SVG) in Rust.
  - Native apps on native, with real DOM on web.
  - Rapid development where a single codebase for all customers is paramount.
- Tertium is NOT for:
  - Apps that need many controls outside the A2UI catalog, as each requires code for all supported platform targets.
  - Games.
  - Pixel-perfect apps.
  - Apps that need camera or mic, such as video conferencing. 

## Open questions
- What pattern do we call the UI A2UI/Rust controller? MVC? MVVM?
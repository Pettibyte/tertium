# Renderer candidates

The [A2UI schema pin](../vendor/a2ui/README.md) does not select package versions. See the [iOS status log](iOS-Status.md) for the tested iOS subset. Status as of December 11, 2026:

| Target | Upstream candidate | Decision and evidence |
| --- | --- | --- |
| Web (DOM) | [`@a2ui/react@0.17.0`](https://www.npmjs.com/package/@a2ui/react/v/0.17.0) and [`@a2ui/web_core@0.17.0`](https://www.npmjs.com/package/@a2ui/web_core/v/0.17.0) | The Web example uses these versions. The form, action, update, and live region markup pass browser tests in Chromium and Firefox. A screen reader test is still open. |
| Android (Jetpack Compose) | [`androidx.a2ui:a2ui-model` and `a2ui-engine`](https://developer.android.com/jetpack/androidx/releases/a2ui), plus `androidx.compose.material3:material3-a2ui`, all `1.0.0-alpha03` | **Blocked at the parser.** In the [published model source](https://dl.google.com/dl/android/maven2/androidx/a2ui/a2ui-model/1.0.0-alpha03/a2ui-model-1.0.0-alpha03-sources.jar), `A2uiJsonMessageParser` accepts only `v0.9` and `v0.9.1`. The pinned form declares `1.0`. Google Maven lists no newer release of the model, engine, or Material3 adapter. No emulator result yet. |
| iOS (SwiftUI) | [`v0.13.0+swift`](https://github.com/a2ui-project/a2ui/tree/v0.13.0%2Bswift), products `A2UISwiftCore`, `A2UISwiftUI`, and `BasicCatalogSwiftUI` | The exact form and update passed on the Swift renderer core and in Simulator. A generated Rust app also passed the form, bound list, and conditional section tests. VoiceOver and later milestone checks remain open. |
| macOS (SwiftUI) | Same pin as iOS: `v0.13.0+swift` (`f30d0c1`). The package declares `platforms: [.iOS(.v17), .macOS(.v14)]` and the renderer has no UIKit imports. | **Evaluation in progress.** The native SwiftUI host is chosen; Mac Catalyst is rejected as the foundation. Probe [`samples/macos-probe`](../samples/macos-probe/README.md) against the shared fixtures is the first check. See the [macOS app target plan](macos-app-target.md) and [macOS status](macos-status.md). |

### Android parser result

The Milestone 1 intake test ran `A2uiJsonMessageParser` from the published `a2ui-model` AAR on JDK 17. A Gson adapter supplied JSON tokens without changing the messages. The parser accepted control messages with `v0.9` and `v0.9.1`. It rejected the [unchanged Tertium form](../samples/validation-form/app/index.t.json) before reading its components:

```text
A2uiValidationException: Unsupported protocol version: 1.0. expected: [v0.9, v0.9.1]
```

The Maven artifact version names the library release, not the wire protocol. This test establishes a parser blocker, not a result for Compose rendering. Milestone 1 proceeds on Web only.

Keep Compose as the Android release path under the current design. Do not downgrade the shared form or substitute an app-specific screen.

### Alpha03 source review

The published source jars for `a2ui-model`, `a2ui-engine`, the four Compose artifacts, and
`material3-a2ui` are available in `/workspaces/a2ui-1.0.0-alpha03/`. That checkout is separate from
this repository. `upstream/` contains the original archives, `src/` contains their extracted Kotlin
sources, and `source-lock.json` records each source URL and SHA-256 hash. The jars retain Apache
2.0 licenses. This is a source snapshot, not a patched implementation or a fork.

The deeper review confirms that alpha03 already supplies Compose components, data bindings, text
input, action dispatch, data-model updates, and accessibility metadata. A compatibility branch
can reuse that machinery. The version gate and representation differences are real, but they do
not establish the size of a rendering upgrade by themselves.

The exact remaining gaps depend on the compatibility path. In particular:

- The Basic Catalog contract names v0.9 URLs and documents v1.0 support as planned.
- The dynamic evaluator recognizes `path` and `call`, not `@path` or `@call`.
- Creation uses a separate message model without inline components or an initial data model.
- Accessibility consumption covers labels and descriptions, not the new live-region attributes.
- The engine action interceptor can replace or consume a parsed action. It does not intercept raw
  JSON or receive the clicked row's data path.

The [alpha03 audit](Android-Alpha03-Audit.md) reproduces the parser rejection with all seven shared
screens on the JVM. It also traces a row-action scope gap and identifies work by sample. Android
rendering and TalkBack remain untested.

### Flutter on Android: evaluation plan

The [A2UI SDK list](https://a2ui.org/concepts/sdks/#renderer-sdk) lists Flutter support for wire version `1.0`. Start with [`a2ui_flutter` 0.6.0](https://pub.dev/packages/a2ui_flutter/versions/0.6.0) and [`a2ui_core` 0.10.0](https://pub.dev/packages/a2ui_core/versions/0.10.0). Pin a compatible Flutter SDK separately from the A2UI schema commit. These are candidates, not tested Tertium dependencies.

**Design limit:** Flutter renders the Basic Catalog as Flutter Material widgets. It uses no WebView, but it does not use Android platform controls. A Flutter app or a Flutter view embedded in an Android activity has the same limit. The [v1 design](Tertium-Design.md#goal) requires platform controls. A passing Flutter test does not clear that release requirement.

1. **Test the exact form first.** Use a small Android-only Flutter runner. Register the upstream `basicCatalog()` with `MessageProcessor` and mount `A2uiSurface` under `MaterialApp`. Feed it the [bundled form](../samples/validation-form/app/index.t.json) without changes. Check the catalog ID, inline components and model, `@path` bindings, and action context. Apply the existing validation update fixture before writing the Rust bridge.
2. **Connect the same Rust app.** Build the example and Tertium runtime as an Android shared library for arm64 devices and x86-64 emulators. Use [Dart FFI](https://docs.flutter.dev/platform-integration/bind-native-code) with a small C interface to open, dispatch, and close a Tertium app session. Define who owns and frees buffers. JSON can carry actions and patches across this first bridge. Keep the session version separate from the A2UI wire version.
3. **Run the full form test.** Pass the renderer action name, source IDs, and resolved context to Rust. Apply the returned `/status` patch as `updateDataModel` on the existing surface. Submit `AB`, then add `C` and resubmit. Check input, focus, cursor position, and TalkBack announcements. Keep keystrokes in Flutter. Do not add a server, `a2ui_agent`, or Dart business rules.
4. **Check the cost before adopting it.** Test a bound `ChildList`, large text, and a release build on an Android device. Record startup time, app size, and any catalog or accessibility gaps. If the form fails, record the blocker. Do not rewrite the form for Flutter.

If the native control requirement stands, keep Flutter as a compatibility test and wait for compatible Compose support. If the requirement changes, consider Flutter as an Android host only. Reuse the shared screen, Rust logic, and app session contract. Keep Web on React and iOS on SwiftUI.

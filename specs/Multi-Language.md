# Multi-language application cores

> This is a historical design study. For Tertium v1, use the [session boundary](#the-boundary-a-session-contract-not-a-shared-abi) only. Tertium v1 uses Rust for app logic. The prototype files cited here are not part of this repository.

**Recommendation: keep Rust as the reference, not a runtime dependency.** Each app chooses one core language for all its intended targets. The framework can offer Rust, Kotlin, or Dart where each language covers those targets. The same DOM, Jetpack Compose, and SwiftUI hosts serve each core. An app writes its behavior and UI declarations once, in the language it chooses.

Kotlin is the best first test of the design. Use Kotlin/JVM on Android, Kotlin/JS on the web, and Kotlin/Native on Apple targets. Dart on web is feasible. Dart on mobile needs a separate proof that a native host can ship and manage the Dart runtime without a Flutter view.

## What the prototype already tells us

The [prototype](Plan-Prototype.md) runs on web and Android. SwiftUI is a target, not an implemented host in this repository. Routes, deep links, and restoration belong to the [future app shell](CONCEPT.md). There is no implemented cross-platform router to port.

- [`market-core`](../crates/market-core/src/lib.rs) owns the records, query rules, edit validation, and locale policy. [`market-a2ui`](../crates/market-a2ui/src/lib.rs) owns the session and surface data. Its [editor protocol](../crates/market-a2ui/src/session.rs) uses typed page, row, edit, label, and error updates. These are not raw A2UI messages.
- The [web bridge](../crates/market-web/src/lib.rs) exports `MarketSession` through `wasm-bindgen` and converts values to JavaScript objects. The [Android bridge](../crates/market-android/src/editor.rs) mirrors Rust types for UniFFI. Neither path requires JSON text for each action.
- The [web editor adapter](../apps/web/src/editor-session.ts) declares its own types and applies batches. The [Android view model](../apps/android/app/src/main/java/dev/natooi/probe/MarketViewModel.kt) applies batches and recovers from sequence gaps. Both hosts manage drafts and focus. Adding another app language is a reason to specify these rules, not to copy them into its SDK.
- The [pinned A2UI schemas](../conformance/schemas) cover the renderer contract. The [shared editor trace](../conformance/fixtures/editor-trace.json) already connects Rust tests, browser tests, and an Android smoke test. It is a starting point for conformance across app languages.

## The boundary: a session contract, not a shared ABI

A2UI describes surfaces, bindings, and UI actions. A separate **session contract** connects the app core to the host. It defines startup, snapshots, ordered events, update batches, and shutdown. Navigation and host capabilities use this contract, not A2UI component properties. The prototype editor types are useful evidence, but `Page`, `Row`, and OHLCV fields do not belong in the generic contract.

```text
App core (one of Rust, Kotlin, Dart)
    Owns domain rules, application state, and UI declarations
        ↕   Versioned session contract
Runtime adapter (selected for the language and target)
        ↕   Host-local session interface
Platform host (one per platform, independent of app language)
    Owns the renderer, navigation integration, and OS capabilities
```

A small interface is enough to start. The names are illustrative:

```text
open(HostInfo, LaunchContext) -> Session
Session.start()               -> Snapshot
Session.dispatch(Event)       -> Batch
Session.snapshot()            -> Snapshot
Session.close()

Event = UiAction | OpenRoute | BackRequest | RouteCommitted | Lifecycle | EffectResult
Batch = { sessionId, sequence, updates[], requests[] }
Request = Navigate | HostEffect
```

The host queues events in order for each session. The app core returns a batch without a synchronous callback into the host. The host applies state updates as one UI transaction. It starts requested effects afterward and sends correlated results back as events. A direct call and an asynchronous message must expose the same behavior. The renderer must not depend on either transport.

The contract defines cancellation, timeouts, queue limits, typed errors, and the lifetime of each session. The host ignores late results after a session closes. A sequence gap triggers a snapshot. A snapshot does not replay effects or replace a draft tied to a surviving editor token. Effects that can outlive the process need a separate durability and deduplication policy. A session sequence number is not proof that a payment or a file write happened exactly once.

The contract owns types and behavior, not the in-memory layout. Use plain JS objects on web where practical and typed records on mobile where practical. A worker or a Dart engine can require message encoding and copies. JSON is useful for fixtures and an early transport comparison, not a requirement for local calls.

The versioned schema defines missing versus null fields, enum tags, error codes, numeric ranges, and string encodings. For example, exact 64-bit IDs or counters need an explicit representation, such as decimal strings, across the JS boundary. Local calendar dates are not timestamps. The host negotiates contract version, catalog version, and supported capabilities at startup. It rejects incompatible required features before the first surface. It can ignore optional fields only where the contract permits it. App upgrades version saved state separately from the session contract.

## Routing, deep links, and navigation

**Platform navigation belongs in each host, not in each language SDK.**

One app route manifest defines stable route IDs, URL patterns, parameter types, aliases, and fallback routes. Generated code can give each language typed route constructors and give each host route tables. The app core owns dynamic policy, such as whether a signed-out user must sign in before opening a stock.

The host owns the actual stack and maps accepted navigation requests to platform operations. A portable contract starts with `push`, `replace`, and `back`. The app observes the committed route rather than maintaining a second copy of the stack. The host must distinguish a request from a committed change and avoid sending its own change back as a new request. Later, nested stacks, tabs, and multiple windows will need stable stack or window IDs. They do not require a general router in every language SDK.

| Case | Shared behavior | Platform host work |
| --- | --- | --- |
| Deep link | Route IDs, parameter rules, canonical URLs, aliases, and invalid-link behavior. The app decides whether to allow or redirect a route. | Web reads the initial URL. Android receives intents and App Links. Apple receives Universal Links or URL callbacks. Deployment owns domain association files and web route rewrites. |
| Back | A transient prompt or modal takes priority over a screen pop. The app handles domain policy, such as permission to discard unsaved changes. | Browser history traversal can occur before notification and cannot always be vetoed. Android predictive Back and SwiftUI gestures need local state and platform-specific behavior. |
| Restoration | Version the saved route and app state. Define precedence for a new external link versus saved navigation state. | Read and write state at the right lifecycle points. Keep focus, selection, and transient UI local. Treat process death as a new session. |

For example, `/market/2025-01-06/S0042` can open the same stock from a cold start or a running session. The host matches the manifest and sends a typed route. The app checks that the stock exists and returns the surface or a redirect. The host uses `replace` for a canonical redirect, not `push`, to prevent a broken Back loop. It queues an early link until the session is ready. Back handling cannot wait on a cross-runtime call in the middle of a gesture. The host needs enough local state to handle the gesture or use an explicit fallback. The web policy cannot promise a prompt on every tab close or browser navigation.

## What stays shared as the framework grows

| Area | One definition or implementation to reuse | Work that still repeats |
| --- | --- | --- |
| UI catalog and rendering | Pin A2UI and the custom catalog. Generate component and action types. Keep the renderer independent of the core language. | Each platform implements its controls, layout, accessibility, text input, and virtualization. New app languages do not add renderer implementations. |
| Host capabilities | Specify typed requests and results for storage, permissions, sharing, notifications, and lifecycle. Include unsupported, denied, and canceled outcomes. | Each platform connects to its APIs and declares permissions or entitlements. Each language SDK gets typed request helpers. The host owns prompts and grants. |
| Persistence and offline work | Share storage format, migration fixtures, and transaction semantics where portability matters. Prefer a host storage capability over three sets of database adapters. | Browser storage, native files, key stores, and background jobs have different guarantees. App-specific sync and conflict rules stay in the chosen core. |
| Localization and data rules | Share translation sources, message keys, exact number and date rules, and fixtures. | Rust uses Fluent today. Other runtimes need a compatible formatter or generated resources with tested semantics. Do not assume locale libraries agree on parsing or plural rules. |
| Update and recovery rules | Share transition rules and replay traces for stale pages, row revisions, snapshots, and draft recovery. | Host reducers and schedulers differ today. Add an implementation per host only where platform APIs require it. Generate a pure reducer only if repeated logic grows. |
| Extensions and observability | Share capability IDs, typed payloads, correlation IDs, and event names. Keep private values out of traces. | A plugin with OS work needs a platform implementation. Runtime startup, stack traces, symbol files, and profiling need language-specific tooling. |
| Build and release | Share the app manifest and CI expectations. Choose one core artifact per build. | Startup, scheduler, ownership, linker settings, distribution, and interop need work for each supported language and target pair. SwiftUI also needs a macOS build lane. |

Portable policy is not portable code by default. If route matching needs code beyond the table, hosts must share an implementation or implement the same behavior and run the same tests. The same choice applies to reconciliation, localization, and future sync algorithms. A schema generator does not generate sound behavior from a record definition.

Start with generated data, types, codecs, and route tables. Limit hand-written SDK code to the session API, idiomatic builders, and runtime glue. Keep platform hooks in the hosts. If a large algorithm starts to drift across hosts, compare a generated implementation, a small shared library, or fewer portable guarantees. A mandatory Rust engine reduces some duplication but retains WASM on the web. It does not deliver the no-Rust-runtime option. A shared Rust tool at build time does not impose that runtime cost.

The largest ongoing cost is the support matrix. A new language adds an SDK and an adapter for each target it supports. A new platform adds a host and renderer, plus adapters for the languages it supports. The framework can keep feature code out of that matrix, but integration tests still cover the supported pairs. An app author does not maintain the same app in three languages. Ports of the market editor exist to prove parity, not as a requirement for downstream apps.

## Kotlin and Dart feasibility

| Core | Browser | Android | Apple mobile |
| --- | --- | --- | --- |
| Rust | Existing WASM plus JS bindings. | Existing native library plus UniFFI. | Native library behind a Swift adapter. This repo does not implement it yet. |
| Kotlin | Kotlin/JS exports a small facade. A JS adapter converts export-friendly values into the host session interface. | Kotlin/JVM Android library. The Compose host calls the core directly on Android Runtime (ART). | Kotlin/Native framework with a narrow Swift-facing facade. SwiftUI stays in the host. |
| Dart | Compile the core to JS. A `dart:js_interop` facade registers a session factory and exchanges plain JS values with the DOM host. | Try a release AOT Flutter module with an engine and no Flutter view. Compose stays in the host. | Try the same headless engine model in a SwiftUI app. Prove release signing, launch on hardware, and engine teardown. |

**Kotlin.** Common app code belongs in Kotlin Multiplatform. Narrow exports keep Kotlin collections, async types, and exceptions out of the host contract. Kotlin/JVM is the standard Android path. The Kotlin compiler emits JVM bytecode, and Android build tools convert it to DEX for ART. The Compose host can call the core directly without JNI. The UI still uses native Android controls.

ART can compile DEX to machine code. That differs from shipping the core as a Kotlin/Native `.so`. Kotlin/Native is not an Android deliverable for this proposal. If a native library becomes a requirement, a separate proof must cover JNI and packaging on the required device and emulator architectures. JetBrains lists the Kotlin/Native Android NDK targets as Tier 3.

**Desktop.** Kotlin/Native is a candidate for GTK 4 through a `.so` with a small C interface. The GTK host owns the widgets and main loop. On Windows, a C# or C++ WinUI 3 host can call a Kotlin/Native DLL on x64. JetBrains lists `mingwX64` as Tier 3 and lists no Windows ARM64 target. Rust can target both Windows x64 and ARM64. Neither desktop host exists in this repository.

**Windows alternative: Kotlin/JVM.** Microsoft provides OpenJDK for Windows x64 and ARM64. The WinUI 3 host can launch the Kotlin/JVM core as a child process and exchange session events and update batches over stdin and stdout. The host keeps keystrokes, focus, and scrolling local. The child process avoids the JNI bindings and thread attachment that an embedded JVM requires. It adds message encoding, startup, shutdown, and recovery work.

A self-contained install includes a Java runtime. `jlink` can build a trimmed runtime image for each architecture, so users do not install Java separately. The project owns the added package size and runtime security updates. A packaged WinUI prototype must measure cold startup, idle memory, installed size, and action latency before the project promises Kotlin support on Windows.

**Write-once objection.** A Kotlin core for web and mobile plus a Rust core for Windows breaks the write-once promise. It requires two implementations of the app behavior and UI declarations. Kotlin/JVM on Windows preserves one Kotlin core across targets because only the compiler backend and runtime adapter change. Rust remains the simpler Windows deployment because it does not need the Java runtime or the child process.

**Dart.** Native AOT code still needs a Dart runtime. The standalone `dart compile` outputs are not a drop-in mobile library for Swift or Kotlin to call. `dart:ffi` and native bindings help Dart call host code. They do not start the VM or create an isolate for the host. Flutter add-to-app documents an engine that can start without an attached view and run non-UI logic. Use typed messages for the first proof. Do not assume that the engine, Flutter plugin ecosystem, or platform channels are free just because the app shows no Flutter UI.

The Dart proof must cover initialization, channel readiness, isolate errors, process recreation, and teardown. It must measure the installed size and idle memory of the engine. Direct Dart VM embedding is a separate project with its own runtime and packaging obligations. If headless Flutter is not acceptable as a dependency, keep Dart web-only until a mobile path meets the release and maintenance requirements.

## Performance: measure the path, not just the language

Kotlin/Native and Dart AOT both use garbage collection. Android ART and the browser also collect garbage. This fact alone does not predict latency. Allocation rates, data layout, startup, bridge copies, and scheduling matter. Kotlin/JVM on Android can eliminate the existing Rust-to-Kotlin crossing. Dart on mobile adds an engine and can add message copies even though the core is native machine code.

Kotlin/JS and Dart-to-JS remove the JS↔WASM boundary for their cores. They do not remove object conversion, library startup, or worker communication. Their compiled JS can be smaller or larger than the current bundle. A compute-heavy sort can run faster in Rust even if a JS core converts the result faster. Keep scrolling, focus, and keystrokes local in all cases. The current benchmark never crosses into Rust for each scroll event.

The [web baseline](prototype/milestone-3/web-benchmarks.md) measures a 20 ms median for the initial surface call and 0.10 ms for the next page call. It combines Rust work and conversion, so neither number measures the WASM crossing alone. Compare optimized builds with the same host, 100,000 records, page size, and action trace. Measure cold download and startup, p50 and p95 interaction latency, frames, memory, and installed size. Time core work, conversion or message transfer, and UI application separately. Include an empty call and representative batches to separate fixed call cost from payload cost. Compare worker-to-worker or main-thread-to-main-thread before crediting a language change.

## Order of work and exit criteria

1. **Remove direct renderer dependencies on Rust bindings.** Put the existing bindings behind the host session interface. Define one typed schema for the smallest useful slice. Replay the editor trace with a fake core and the Rust core. Both hosts must use the same renderer code for either core.
2. **Add a two-screen flow in Rust.** Define the route manifest and one typed host effect. Cover cold and warm deep links, `push`, `replace`, Back, dirty modal dismissal, and restoration. Verify that sequence gaps and late effect results do not corrupt a new session.
3. **Prove Kotlin on the same hosts.** Use Kotlin/JVM on Android and Kotlin/JS on the web. Port enough of the market editor to replay the same trace. Switch cores at build time without changing the renderer. Add a minimal SwiftUI host before claiming Apple support.
4. **Prove Dart on web, then test mobile embedding.** Use the same renderer on web. Build small release apps on Android and iOS that run a Dart session without a Flutter view. Verify that the host can start and close the session on real devices. Set packaging, startup, and memory budgets from measured baselines before promoting Dart mobile support.
5. **Make compatibility a release requirement.** Run shared state and effect traces against every core. Verify invalid inputs, version mismatches, failed effects, stale results, and restart behavior. Run platform UI tests for each supported pair without copying test logic into every SDK. Treat the spec and fixtures as authoritative if Rust and another implementation disagree.

## Sources:

- [Kotlin/Native and supported targets](https://kotlinlang.org/docs/native-target-support.html)
- [Kotlin Multiplatform on Android](https://developer.android.com/kotlin/multiplatform)
- [Android platform architecture and ART](https://developer.android.com/guide/platform)
- [Kotlin/Native dynamic libraries](https://kotlinlang.org/docs/native-dynamic-libraries.html)
- [Rust platform support](https://doc.rust-lang.org/rustc/platform-support.html)
- [Microsoft OpenJDK for Windows x64 and ARM64](https://learn.microsoft.com/en-us/java/openjdk/download)
- [Java runtime images with jlink](https://docs.oracle.com/en/java/javase/25/docs/specs/man/jlink.html)
- [JNI Invocation API](https://docs.oracle.com/en/java/javase/25/docs/specs/jni/invocation.html)
- [Kotlin/JS exports](https://kotlinlang.org/docs/js-to-kotlin-interop.html)
- [Kotlin/Native interoperability with Swift and Objective-C](https://kotlinlang.org/docs/native-objc-interop.html)
- [Kotlin/Native memory management](https://kotlinlang.org/docs/native-memory-manager.html)
- [Dart compilation targets and runtime](https://dart.dev/tools/dart-compile)
- [Dart JavaScript interoperability](https://dart.dev/interop/js-interop)
- [Flutter add-to-app and engine support](https://docs.flutter.dev/add-to-app)
- [Flutter native interoperability](https://docs.flutter.dev/interop)

---
title: "Use async libraries and HTTP"
nav_order: 100
---

# Use async libraries and HTTP

You can call async Rust libraries from a page controller. Tertium polls the page future and supplies a Rust `Waker`. Your app supplies the library and any I/O runtime it needs.

When a pending operation wakes the future, the host schedules another turn on the session thread. The controller resumes there without another click or a polling timer. You do not register a host callback or call the session yourself.

## Does the library need an adapter?

If the future supports your target and needs no additional runtime, use `.await` directly. The future must return promptly when pending and arrange to wake the supplied `Waker` when it can make progress.

A library can support `Waker` and still require a particular runtime for sockets or timers.

| Library interface | What your app does |
| --- | --- |
| Future with no unmet runtime requirements | Await it directly. No adapter is necessary. |
| Future that requires Tokio on native targets | Spawn the operation on a shared Tokio runtime. Await its `JoinHandle` in the controller. |
| One completion callback | Send the owned result through a one-shot channel. Await the receiver in the controller. |
| Blocking native call | Run it on a worker. Return the result through an async channel or task handle. |
| Browser Promise | Use a Rust binding that returns a future, or convert the Promise with `wasm_bindgen_futures::JsFuture`. |

Keep the page context and model on the session thread. Give workers owned inputs and return owned results. Never block the UI thread with `block_on`, a blocking receive, or a thread join.

## Call an HTTP API with `reqwest`

Add the client to your app's Cargo dependencies, not to a generated host project. For example, `reqwest` supports both native Rust and browser WASM. This helper uses the same request code on both targets:

```rust
// Treat HTTP 4xx and 5xx responses as errors before reading the body.
async fn get_text(client: reqwest::Client, url: String) -> reqwest::Result<String> {
    client.get(url).send().await?.error_for_status()?.text().await
}
```

**Native:** Create one shared Tokio runtime with I/O and timers enabled. Keep it alive while the app uses it. Reuse a client and pass a clone into each task. In this example, `io` is a `tokio::runtime::Handle`:

```rust
// Run the request on Tokio. Await completion on the session thread.
#[cfg(not(target_arch = "wasm32"))]
let response = io.spawn(get_text(client.clone(), url)).await?;
```

The `?` propagates the task's `JoinError` to the caller. The enclosing function must accept that error type. `response` still contains the HTTP result. Handle request failures before you update the page model.

**Browser WASM:** The browser version of `reqwest` uses Fetch. Await the helper directly:

```rust
// The browser drives the network operation.
#[cfg(target_arch = "wasm32")]
let response = get_text(client.clone(), url).await;
```

The browser enforces its security rules, including CORS. The standard Tertium Web build does not provide native threads or raw TCP sockets. Keep native runtime dependencies behind target-specific Cargo settings. A native-only library needs a browser alternative, not just a different waker.

Keep these execution differences in your app's API module. The controller can then call one async function on both targets.

## Adapt a callback and handle cancellation

For a single completion, create a channel such as `futures_channel::oneshot::channel()`. Move the sender into the callback and await the receiver in the page future. The channel wakes the future when the callback sends the result. If the page has gone away, the send can fail. Discard that late result.

Tertium drops the page's futures when it replaces the page or closes the session. That does not necessarily stop work outside the page. For example, dropping a Tokio `JoinHandle` detaches the task. If the request must stop, use the library's cancellation mechanism when the page future drops. Cancellation cannot undo a write the server has already accepted.

## Working example

The [Weather sample](https://github.com/Pettibyte/tertium/blob/main/samples/weather/src/nws.rs) uses this shape on both targets: native builds spawn the request on a shared Tokio runtime, and the browser build awaits fetch directly. Its [offline session tests](https://github.com/Pettibyte/tertium/blob/main/samples/weather/src/test_server.rs) answer NWS paths from a local fixture server, so real `reqwest` requests wake a real Tertium session without network access.

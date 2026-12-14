# HTTP and session wake-up trial (4.4)

**A real HTTP response woke a pending Tertium session without user input or a polling timer.**
HTTP connects the app to a test server. The session notifies its host through an in-process callback, not HTTP.

- The [native integration test](#native-session-integration-test) verifies this wake mechanism with `reqwest` and Tokio.
- The [standalone probe](#release-measurements) measures client costs and exercises cancellation without a Tertium session.

The Linux probe added 1,839,320 bytes (about 1.84 MB) and one worker with the sample's `http` feature enabled.
The Web probe added 211 gzip bytes for the JavaScript Fetch adapter. Neither figure measures the wake mechanism.

Tertium has no built-in HTTP client. These costs matter to a framework decision only if Tertium proposes one.
For an app estimate, measure your own release build on each target. See [Use async libraries and HTTP](../../docs/user/async-io.md).

## Run on Linux

Use the repository devcontainer with the Rust `wasm32-unknown-unknown` target, Node, global Playwright, and its Chromium installation.
From the repository root, run:

```sh
cd samples/http-trial
sh build.sh
NODE_PATH=$(npm root -g) node trial.cjs
```

The script starts a temporary server on `127.0.0.1` and uses an OS-assigned port.
It exits with an error if an assertion fails. The build uses this directory's Cargo workspace, lockfile, and `target/` directory.
Neither the control nor the HTTP build depends on framework crates.

## Release measurements

Linux x86-64, Rust 1.100.0, Node 22.23.5, Playwright 1.65.1, headless Chromium 159.0.8154.6.
Both builds use `opt-level = "s"`, LTO, stripped symbols, and abort on panic.
The control delivers a successful result asynchronously without a data request.

| Metric | Control | HTTP | Change |
|---|---:|---:|---:|
| Native executable, bytes | 338,960 | 2,178,280 | +1,839,320 |
| Native startup, ms | 2.49 | 2.73 | +0.24 |
| Native idle RSS, KiB | 2,296 | 3,928 | +1,632 |
| Native threads, including owner and input | 2 | 3 | +1 |
| Native file descriptors | 3 | 6 | +3 |
| Web assets, gzip bytes | 9,076 | 9,287 | +211 |
| Web startup, ms | 9.7 | 10.8 | +1.1 |
| Web idle JS heap, KiB | 1,077 | 1,077 | 0 |
| Dedicated Web Workers | 0 | 0 | 0 |

The driver compresses each file separately with gzip level 9. HTML used 114 bytes, owner JS 604, and WASM 8,249.
Only the transport JS changed, from 109 to 320 bytes. The WASM files matched byte for byte.
Both pages load WASM with Fetch. Only the HTTP page uses Fetch for application data.

Startup and idle values are medians of five fresh processes or pages. Native startup runs from spawn to the ready line.
Web startup runs from navigation to owner registration in an existing browser. The server disables caching and serves uncompressed files.
The driver samples idle memory after 100 ms, before the first data request.
Web memory covers the JS heap after garbage collection, not WASM memory, browser RSS, or network services.
Small timing differences varied between runs. They do not establish a startup regression.

## Lifecycle results

Both clients passed the same checks. The server observed **107 requests and 103 disconnects before response completion per client**.
It closed each connection after one response. Each cancellation test waited for the server to receive the request first.

- During a 300 ms request, the owner acknowledged input while the result was still pending. This took 7.05 ms native and 3.07 ms Web, including request dispatch. Both clients then received `ok`.
- A 150 ms deadline stopped a request with a 1,000 ms response delay.
- A simulated background transition kept a completed result invisible until the foreground transition.
- Route replacement cancelled the old request. An injected failure with its old generation did not change the new pending request.
- Two sessions had requests in flight. Closing one discarded a late failure and left the other free to complete.
- Each of 100 additional open, request, and close cycles ended with zero live Tokio tasks or pending Web jobs and zero pending server responses.

| Completed cycles | 10 | 50 | 100 |
|---|---:|---:|---:|
| Native RSS, KiB | 4,320 | 4,328 | 4,332 |
| Native threads / file descriptors | 3 / 6 | 3 / 6 | 3 / 6 |
| Web JS heap, KiB | 1,158 | 1,158 | 1,166 |
| Dedicated Web Workers | 0 | 0 | 0 |

Counts returned to idle levels. Memory rose slightly. This short run does not rule out slow leaks.

## What this proves

`src/lib.rs` owns two session slots and rejects stale generation tags. No worker has a session pointer.
`src/main.rs` shares one reqwest 0.12.28 client and one Tokio 1.54.2 runtime across both slots.
An owned result wakes the parked owner through an MPSC channel. The owner never waits for a specific request.
On Web, `web/http.js` uses Fetch and `AbortController`. `web/app.js` posts a browser task for delivery.
The driver's state reads observe results but do not poll futures or deliver results.

The size and lifecycle probe does not use `tertium-session`, its waker, or a renderer.
The input check detects a blocked dispatcher, not dropped frames. Background signals do not suspend the OS process or browser tab.
The native build includes rustls, but the endpoint uses plain HTTP and a numeric loopback address.
The trial does not measure TLS negotiation, DNS workers, persistent connections, or mobile binaries.

## Native session integration test

From `samples/http-trial`, run the separate test:

```sh
cargo test --locked --features http --test session_http
```

**Result: 1 passed, 0 failed.** The loopback server withheld its response until `TertiumAppSession` returned from attachment with the load future pending.
The page awaited a Tokio `JoinHandle` for the reqwest request. Completion woke the session through its registered callback.
The owner dispatched `Event::Wake` only after that notification. The resulting batch contained the response body `es` as its language tag.
No user input, lifecycle event, or polling timer drove completion.

`tertium-session` is a development dependency of this sample only. Both native and both WASM release artifacts retained their original SHA-256 hashes.

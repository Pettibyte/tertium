---
title: "Run an optional HTTP server"
nav_order: 70
published: false
---

# Run an optional HTTP server

You can add an HTTP server to a Tertium app without changing how its screens run. The server is a separate native Rust executable. It needs neither WASM nor an A2UI renderer.

> This guide describes a proposed server target. The server build and endpoint attributes are not implemented yet and may never be.

## What runs where

| Target | What it runs |
| --- | --- |
| Web client | A2UI screens and Rust page controllers compiled to WASM. |
| Android and iOS clients | A2UI screens and Rust page controllers compiled to native code. |
| Optional HTTP server | Rust endpoint handlers, request authentication, and server-only dependencies. |

The targets can share Rust request and response types. Server handlers and their private dependencies stay out of client builds. Keep secrets in the server environment, not in shared code. A Web app can use static hosting if it has no Tertium endpoints to serve. If it uses endpoints, deploy the server alongside the Web app or separately.

## Define endpoint routes

Put endpoint controllers in `api/`. By default, `api/time.t.rs` maps to `/api/time`. The `get` method handles HTTP `GET`. An endpoint does not need a `.t.json` file. See [Return JSON from a route](json-api.md) for a complete example.

To expose the clock at `/status/time` instead, set an explicit path on the controller:

```rust
#[tertium::endpoint(path = "/status/time", access = PageAccess::Public)]
impl Time {
    fn get() -> TimeResponse {
        TimeResponse {
            current_time: Utc::now(),
        }
    }
}
```

`path` is an absolute URL path. It replaces the default path rather than adding an alias. Tertium validates the path at build time and rejects duplicate endpoint paths for the same HTTP method. The override changes the public URL, not the target: `api/time.t.rs` still runs only on the server.

## Connect your app’s session handling

**Tertium owns the wiring.** It matches HTTP requests to handlers, applies the declared access policy, and serializes typed responses. For a protected request, Tertium calls the app’s session verifier. It passes a verified `CurrentUser` to the handler or returns `401 Unauthorized` without calling it.

**Your app owns identity and sessions.** It checks credentials, establishes and ends sessions, and supplies the verifier that resolves a request to a user. It also enforces access rules for specific records and actions. Tertium does not prescribe how the client presents a session or how the server stores it.

A protected client page uses its access policy to decide where to navigate. A protected endpoint uses its policy to decide whether to serve an HTTP request. Setting the current user in a page controller does not create a server session or authenticate an HTTP request.

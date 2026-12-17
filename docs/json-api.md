---
title: "Return JSON from a route"
nav_order: 80
published: false
---

# Return JSON from a route

A Tertium route can return data instead of a screen. This tutorial adds two endpoints: a public clock and a protected route that returns the signed-in username.

> This tutorial describes a proposed server API. The endpoint macro and HTTP server are not implemented yet.

## 1. Create a public clock endpoint

Add `chrono` and `serde` to your app’s `Cargo.toml`. Enable the `serde` feature of `chrono` and the `derive` feature of `serde`.

Create `api/time.t.rs`:

```rust
use chrono::{DateTime, Utc};
use serde::Serialize;
use tertium::PageAccess;

pub(crate) struct Time;

#[derive(Serialize)]
pub(crate) struct TimeResponse {
    current_time: DateTime<Utc>,
}

#[tertium::endpoint(access = PageAccess::Public)]
impl Time {
    fn get() -> TimeResponse {
        TimeResponse {
            current_time: Utc::now(),
        }
    }
}
```

The `api/` directory maps to `/api`. Unlike a screen in `app/`, an endpoint has no companion `.t.json` file. The `get` method handles an HTTP `GET` request, not an A2UI action. `PageAccess::Public` explicitly allows requests without sign-in.

## 2. Read the response

With the HTTP server running, open `/api/time` in a browser. The server returns `200 OK` with `Content-Type: application/json`. The response looks like this:

```json
{
  "current_time": "2026-04-10T15:04:05Z"
}
```

The handler reads the clock on each request. Tertium serializes the typed response as JSON, and the timestamp uses RFC 3339 in UTC.

## 3. Return the signed-in user

Create `api/whoami.t.rs` on the same site as the [sign-in form](auth.md):

```rust
use serde::Serialize;
use tertium::{CurrentUser, PageAccess};

pub(crate) struct WhoAmI;

#[derive(Serialize)]
pub(crate) struct WhoAmIResponse {
    username: String,
}

#[tertium::endpoint(access = PageAccess::Authenticated)]
impl WhoAmI {
    fn get(user: &CurrentUser) -> WhoAmIResponse {
        WhoAmIResponse {
            username: user.username.clone(),
        }
    }
}
```

This example assumes that the app establishes a server session at sign-in and that the request carries the session credentials. The app supplies the session verifier. Tertium calls it and passes `CurrentUser` to `get` only if the verifier accepts the session. The endpoint does not trust the username from the request or the page’s client state. This tutorial does not implement session handling.

After you sign in as `alex`, open `/api/whoami`. The endpoint returns `200 OK` with this JSON:

```json
{
  "username": "alex"
}
```

Without a valid session, Tertium returns `401 Unauthorized` and does not call `get`. An API request does not redirect to the sign-in page. The endpoint returns only the username and marks the response `Cache-Control: no-store`.

Both endpoints run on the [optional HTTP server](http-server.md). That guide explains the server build and how to override an endpoint path.

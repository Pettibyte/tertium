---
title: "Use device capabilities"
nav_order: 90
---

# Use device capabilities

Use the system API from Rust when a page needs something outside its UI. For example, a page can remember a filter without knowing whether it runs in a browser or on a phone.

> Local key-value storage is implemented on Web, iOS, and macOS. Location, file upload, and motion sensors are roadmap sketches, not available APIs.

## Save a preference

This example saves the last filter used in an approval queue. Call these functions from the page controller. The A2UI screen binds to the filter value, not to device storage.

```rust
use tertium::{System, StorageError};

const FILTER_KEY: &str = "approvals.last_filter.v1";

pub(crate) async fn load_filter(system: &System) -> Result<String, StorageError> {
    let value = system.storage().get::<String>(FILTER_KEY).await?;
    Ok(value.unwrap_or_else(|| "pending".to_owned()))
}

pub(crate) async fn save_filter(system: &System, filter: &str) -> Result<(), StorageError> {
    system.storage().set(FILTER_KEY, filter).await
}

pub(crate) async fn reset_filter(system: &System) -> Result<(), StorageError> {
    system.storage().remove(FILTER_KEY).await
}
```

The controller gets `System` from its action context with `ctx.system()`. The app does not create a browser or mobile adapter. The API uses Rust types for values and Serde to encode them as JSON. The app owns the meaning and version of each key.

| Operation | Result |
| --- | --- |
| `get::<T>(key)` | Returns `Ok(None)` for a missing key. A stored value that does not decode as `T` returns an error. |
| `set(key, value)` | Creates or replaces one value. Success means the host store accepted the write. |
| `remove(key)` | Removes one value. A missing key also returns success. |

The API distinguishes invalid keys, encoding or decoding errors, quota limits, and unavailable storage. If a read fails, handle the error instead of treating it as a missing key. If a write fails, keep the current filter usable and do not report that it was saved.

## Know what stays on the device

Storage belongs to the app installation or browser origin. Browser data can disappear because of browser policy or user action. Storage is not a secret store. Do not put passwords or session credentials there. If an app stores drafts per account, the app must separate users’ keys and decide what remains after sign-out.

V1 does not provide sync, cross-key transactions, or local queries. The app decides what to cache, when to retry, and how to resolve conflicts. IndexedDB is a roadmap candidate for queryable Web storage, not a requirement for this API.

## How Tertium connects the controller to the host

The Rust API turns each call into a typed host request. The generated host returns the result with the request ID. The controller’s future resumes with that result. The host can deliver the result while the controller waits. The controller must not block the UI thread. Tertium discards late results for a closed session.

The Web host uses namespaced browser storage; the iOS and macOS hosts use an app-private file store. There is no Android host yet. The Rust API does not expose the underlying mechanism. The optional HTTP server does not have access to the client’s device storage.

## Roadmap capabilities

The same `System` boundary can expose these APIs later. The app requests a capability from Rust. The host opens the system prompt or picker and reports the result. Apps must handle `Unsupported`, `PermissionDenied`, and cancellation where applicable.

| Capability | Proposed first slice | Platform limits |
| --- | --- | --- |
| Location | `system.location().current(options)` returns latitude, longitude, accuracy in meters, and the measurement time. | Start with a single foreground fix. Report timeouts and denied permission. A request for more accuracy does not guarantee precise location. |
| File upload | `system.files().pick(options)` returns an opaque file handle and metadata. The app supplies the destination. A host upload operation streams the file and reports progress, cancellation, or failure. | Use a browser file picker or the native document picker. Do not expose native paths or send the entire file through the Rust UI bridge. The server still validates the upload. |
| IMU | `system.motion().subscribe(options)` streams foreground accelerometer and gyroscope samples where available. | Define units, axes, and timestamps in the contract. Report unavailable sensors and permission restrictions. Limit the sample rate and stop delivery when the app leaves the foreground or closes the subscription. |

Start permission-sensitive operations from an explicit user action. A host must preserve any user activation required by the platform. In particular, a Web file picker cannot wait for an arbitrary asynchronous round trip before it opens.

## Check local storage on each target

1. Save a filter, restart the app, and check that it loads the same filter.
2. Reset the filter, restart the app, and check that it uses `pending`.
3. Simulate an unavailable store and check that the current filter still works.
4. Read a saved value as the wrong type. Check that it reports a decoding error, not a missing key.

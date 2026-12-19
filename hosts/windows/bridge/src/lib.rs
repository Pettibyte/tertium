//! Matched-build C ABI for the Windows host, mirroring `tertium_ios.h` with
//! Windows names. Only the owner thread can borrow or release a session; a
//! worker can post a registration number, never a handle.
//!
//! The crate builds a cdylib so the lifecycle test and the FFI smoke test run
//! against the real DLL, and an rlib so matched app builds link the handle
//! lifecycle and reuse [`into_handle`] instead of duplicating the open path.
//! The standalone DLL's `tertium_windows_open` uses a built-in minimal
//! session factory; matched app builds export their own `tertium_windows_open`
//! over the generated session factory, the way Apple targets export
//! `tertium_ios_open`.

use std::{
    ffi::{CStr, CString, c_char},
    io::Write,
    ptr,
    sync::Arc,
};
use tertium_bridge::into_handle;
use tertium_session::{SessionError, TertiumAppSession};

// The host captures stderr. A failed diagnostic must not panic across the C boundary.
fn log_diagnostic(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// The standalone session: one routed page with the validation-form shape,
/// mirroring the fixture the session targets test against.
#[cfg(feature = "standalone")]
const FORM: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"shared_form","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Text","text":"shared form"}]}}"#;

/// One typed action input, mirroring the validation-form fixture.
#[cfg(feature = "standalone")]
#[derive(serde::Deserialize)]
struct Input {
    reference: String,
}

/// Open the built-in minimal session for the standalone DLL. Matched app
/// builds replace this entry point with their own exported `open`.
#[cfg(feature = "standalone")]
fn default_open(wake: Arc<dyn Fn() + Send + Sync>) -> Result<TertiumAppSession, SessionError> {
    use std::{cell::RefCell, rc::Rc};
    use tertium_session::{AccessDecision, RouteSpec};

    let route = RouteSpec {
        pattern: "/",
        surface_id: "shared_form",
        surface_json: FORM,
        sign_in: false,
        access: Box::new(|_| Ok(AccessDecision::Allow)),
        configure: Box::new(|session, _| {
            let updates = Rc::new(RefCell::new(Vec::new()));
            let changes = updates.clone();
            session.set_model(
                || Ok(serde_json::json!({"reference": "", "status": ""})),
                move || Ok(changes.take()),
            )?;
            session.register_async("check_reference", "submit", move |_, input: Input| {
                let updates = updates.clone();
                Box::pin(async move {
                    let status = if input.reference == "AB" {
                        "Enter at least three characters."
                    } else {
                        "Code accepted."
                    };
                    updates.borrow_mut().push(("/status".into(), serde_json::json!(status)));
                })
            })
        }),
    };
    let mut session = TertiumAppSession::open_routed(vec![route], None, None, wake)?;
    session.set_session_id(7)?;
    Ok(session)
}

/// Open the built-in session and transfer its handle and positive ID to the owner.
///
/// # Safety
/// `session_id` must be null or writable for one u32. `wake` must remain callable
/// from any thread even after close and must only schedule deferred delivery.
#[cfg(feature = "standalone")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_windows_open(
    registration: u64,
    wake: Option<extern "C" fn(u64)>,
    session_id: *mut u32,
) -> *mut TertiumAppSession {
    // The callback can race with close. The host resolves the number on the UI dispatcher.
    // SAFETY: into_handle documents the same caller contract; forward the arguments verbatim.
    unsafe { into_handle(default_open, registration, wake, session_id) }
}

/// Build the Windows open path over an app-supplied compiled-session factory.
/// Matched app builds export `tertium_windows_open` by calling this, the way
/// Apple targets call `into_handle`; linking this crate into the app cdylib is
/// also what re-exports the lifecycle symbols below.
pub fn open_with(
    open: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> Result<TertiumAppSession, SessionError>,
    registration: u64,
    wake: Option<extern "C" fn(u64)>,
    session_id: *mut u32,
) -> *mut TertiumAppSession {
    // SAFETY: into_handle documents the same caller contract; this wrapper only forwards.
    unsafe { into_handle(open, registration, wake, session_id) }
}

/// Return the session codec's batch verbatim, an input rejection, or null on failure.
///
/// # Safety
/// On the owner thread, pass null or a live, exclusive handle from
/// [`tertium_windows_open`]. `event` must be null or an immutable C string in
/// one separate allocation for this call. Return each non-null result once to
/// [`tertium_windows_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_windows_dispatch(
    session: *mut TertiumAppSession,
    event: *const c_char,
) -> *mut c_char {
    // SAFETY: Null yields None. The owner guarantees exclusive access for this call.
    let Some(session) = (unsafe { session.as_mut() }) else {
        return ptr::null_mut();
    };
    if event.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: The non-null event stays readable and unchanged through its NUL.
    let Ok(input) = unsafe { CStr::from_ptr(event) }.to_str() else {
        return ptr::null_mut();
    };
    // Transfer an independent string without encoding the batch a second time.
    match session.dispatch_json(input).inspect_err(|error| {
        error.report(Some(session.session_id()), log_diagnostic);
    }) {
        Ok(batch) => CString::new(batch).map_or(ptr::null_mut(), CString::into_raw),
        Err(error) if !error.is_fatal() => c"{\"rejected\":true}".to_owned().into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// Consume the handle once. Null is a no-op.
///
/// # Safety
/// The owner thread must pass null or a live, exclusive handle from
/// [`tertium_windows_open`]. Do not use the handle again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_windows_close(session: *mut TertiumAppSession) {
    // Close the wake token before destroying app state.
    if !session.is_null() {
        // SAFETY: The owner returns the original Box::into_raw pointer exactly once.
        let mut session = unsafe { Box::from_raw(session) };
        session.close();
    }
}

/// Release a response after the host copies it. Null is a no-op.
///
/// # Safety
/// Pass null or an unmodified response from [`tertium_windows_dispatch`] exactly
/// once, after all readers have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_windows_free(response: *mut c_char) {
    // The Rust allocator owns this string.
    if !response.is_null() {
        // SAFETY: The caller returns sole ownership of the unchanged CString::into_raw allocation.
        drop(unsafe { CString::from_raw(response) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::sync::atomic::{AtomicU64, Ordering};

    static NOTIFIED: AtomicU64 = AtomicU64::new(0);

    extern "C" fn notify(id: u64) {
        // Only the ID may cross the worker boundary.
        NOTIFIED.store(id, Ordering::SeqCst);
    }

    /// The exported open writes the session ID and hands back a live handle.
    #[test]
    fn opens_with_a_positive_session_id() {
        let mut id = 0;
        // SAFETY: The ID slot is writable and the callback has static lifetime.
        let handle = unsafe { tertium_windows_open(33, Some(notify), &mut id) };
        assert!(!handle.is_null());
        assert_eq!(id, 7);
        // SAFETY: The owner closes the live handle once.
        unsafe { tertium_windows_close(handle) };
    }

    /// A malformed event is rejected, not fatal: the response frees and the
    /// session stays usable. A valid event returns the codec batch.
    #[test]
    fn dispatch_rejects_bad_input_and_batches_good_input() {
        let mut id = 0;
        // SAFETY: The ID slot is writable and the callback has static lifetime.
        let handle = unsafe { tertium_windows_open(1, Some(notify), &mut id) };
        assert!(!handle.is_null());

        let startup = c"{\"kind\":\"startup\",\"path\":\"/\",\"foreground\":true}";
        // SAFETY: Only this thread uses the handle; both inputs are static C strings.
        let (batch, rejection) = unsafe {
            let batch = tertium_windows_dispatch(handle, startup.as_ptr());
            let rejection = tertium_windows_dispatch(handle, c"{}".as_ptr());
            (batch, rejection)
        };
        assert!(!rejection.is_null());
        // SAFETY: The non-null rejection is a C string until freed below.
        let rejected: Value =
            serde_json::from_slice(unsafe { CStr::from_ptr(rejection) }.to_bytes()).unwrap();
        assert_eq!(rejected, json!({"rejected": true}));
        // SAFETY: Deserialization owns its data; return the pointer once.
        unsafe { tertium_windows_free(rejection) };

        assert!(!batch.is_null());
        let value: Value =
            serde_json::from_slice(unsafe { CStr::from_ptr(batch) }.to_bytes()).unwrap();
        assert_eq!(value["sequence"], 1);
        assert_eq!(value["sessionId"], 7);
        // SAFETY: Each response is consumed exactly once; then the handle.
        unsafe {
            tertium_windows_free(batch);
            tertium_windows_close(handle);
        }
    }

    /// Null arguments are no-ops, and the worker callback may fire after close.
    #[test]
    fn nulls_are_noops_and_late_wakes_only_post_ids() {
        // SAFETY: Null arguments are permitted by the documented contract.
        unsafe {
            assert!(tertium_windows_open(0, Some(notify), ptr::null_mut()).is_null());
            assert!(tertium_windows_open(1, None, &mut 0).is_null());
            assert!(tertium_windows_dispatch(ptr::null_mut(), c"{}".as_ptr()).is_null());
            tertium_windows_close(ptr::null_mut());
            tertium_windows_free(ptr::null_mut());
        }

        let mut id = 0;
        // SAFETY: The ID slot is writable and notify has static lifetime.
        let handle = unsafe { tertium_windows_open(u64::MAX, Some(notify), &mut id) };
        assert!(!handle.is_null());
        // SAFETY: The owner passes a permitted null event, then consumes the handle.
        unsafe {
            assert!(tertium_windows_dispatch(handle, ptr::null()).is_null());
            tertium_windows_close(handle);
        }
        // A worker holding the scheduler after close may still post the ID.
        NOTIFIED.store(0, Ordering::SeqCst);
        std::thread::spawn(|| notify(u64::MAX)).join().unwrap();
        assert_eq!(NOTIFIED.load(Ordering::SeqCst), u64::MAX);
    }
}
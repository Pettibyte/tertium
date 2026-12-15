//! Matched-build C ABI. Only the owner thread can borrow or release a session.
//! A worker can post a registration number, never a handle or Swift object.

use std::{
    ffi::{CStr, CString, c_char},
    io::Write,
    ptr,
    sync::Arc,
};
use tertium_session::{SessionError, TertiumAppSession};

// Xcode captures stderr. A failed diagnostic must not panic across the C boundary.
fn log_diagnostic(message: &str) {
    let _ = writeln!(std::io::stderr(), "{message}");
}

/// Open the compiled app and transfer its handle and positive ID to the owner.
///
/// # Safety
/// `session_id` must be null or writable for one u32. `wake` must remain callable
/// from any thread even after close and must only schedule deferred delivery.
pub unsafe fn into_handle(
    open: impl FnOnce(Arc<dyn Fn() + Send + Sync>) -> Result<TertiumAppSession, SessionError>,
    registration: u64,
    wake: Option<extern "C" fn(u64)>,
    session_id: *mut u32,
) -> *mut TertiumAppSession {
    // The callback can race with close. Swift resolves the number on the main queue.
    let Some(wake) = wake else {
        return ptr::null_mut();
    };
    if registration == 0 || session_id.is_null() {
        return ptr::null_mut();
    }
    let session = match open(Arc::new(move || wake(registration))) {
        Ok(session) => session,
        Err(error) => {
            error.report(None, log_diagnostic);
            return ptr::null_mut();
        }
    };
    // SAFETY: We rejected null. The caller supplies aligned, writable storage for one u32.
    unsafe { session_id.write(session.session_id()) };
    Box::into_raw(Box::new(session))
}

/// Return the session codec's batch verbatim, an input rejection, or null on failure.
///
/// # Safety
/// On the owner thread, pass null or a live, exclusive handle from [`into_handle`].
/// `event` must be null or an immutable C string in one separate allocation
/// for this call. Return each non-null result once to [`tertium_ios_free`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_ios_dispatch(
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
/// The owner thread must pass null or a live, exclusive handle from [`into_handle`].
/// Do not use the handle again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_ios_close(session: *mut TertiumAppSession) {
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
/// Pass null or an unmodified response from [`tertium_ios_dispatch`] exactly once,
/// after all readers have finished.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tertium_ios_free(response: *mut c_char) {
    // The Rust allocator owns this string.
    if !response.is_null() {
        // SAFETY: The caller returns sole ownership of the unchanged CString::into_raw allocation.
        drop(unsafe { CString::from_raw(response) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;
    use serde_json::{Value, json};
    use std::{
        cell::RefCell,
        rc::Rc,
        sync::atomic::{AtomicU64, Ordering},
    };
    use tertium_session::{AccessDecision, RouteSpec};

    static NOTIFIED: AtomicU64 = AtomicU64::new(0);
    // A minimal checked screen: the bridge test needs the codec, not the
    // renderer fixture, and the session rejects createSurface.dataModel.
    const FORM: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"shared_form","catalogId":"https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json","components":[{"id":"root","component":"Text","text":"shared form"}]}}"#;

    extern "C" fn notify(id: u64) {
        // Only the ID may cross the worker boundary.
        NOTIFIED.store(id, Ordering::SeqCst);
    }

    extern "C" fn ignore_wake(_: u64) {
        // Keep unrelated sessions out of the worker registration assertion.
    }

    fn open(wake: Arc<dyn Fn() + Send + Sync>) -> Result<TertiumAppSession, SessionError> {
        // Mirror the generated page factory without linking a standalone app into this crate.
        #[derive(Deserialize)]
        struct Input {
            reference: String,
        }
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
                    || Ok(json!({"reference":"","status":""})),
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
                        updates.borrow_mut().push(("/status".into(), json!(status)));
                    })
                })
            }),
        };
        let mut session = TertiumAppSession::open_routed(vec![route], None, None, wake)?;
        session.set_session_id(7)?;
        Ok(session)
    }

    #[test]
    fn dispatches_shared_events_without_wrapping_batches() {
        // Free every Rust allocation exactly once, including recoverable rejections.
        let mut id = 0;
        // SAFETY: The ID slot is writable and the callback has static lifetime.
        let handle = unsafe { into_handle(open, 33, Some(ignore_wake), &mut id) };
        assert!(!handle.is_null());
        assert_eq!(id, 7);
        let steps: Vec<Value> = serde_json::from_str(include_str!(
            "../../../../tests/session/form-cases.json"
        ))
        .unwrap();
        for mut step in steps {
            let input = CString::new(step["event"].to_string()).unwrap();
            // SAFETY: This thread owns the live handle and input outlives dispatch.
            let pointer = unsafe { tertium_ios_dispatch(handle, input.as_ptr()) };
            assert!(!pointer.is_null());
            // SAFETY: The non-null response is a C string until we free it below.
            let actual: Value =
                serde_json::from_slice(unsafe { CStr::from_ptr(pointer) }.to_bytes()).unwrap();
            // SAFETY: Deserialization owns its data. Return the original pointer once.
            unsafe { tertium_ios_free(pointer) };
            if step["rejected"] == true {
                assert_eq!(actual, json!({"rejected":true}));
            } else {
                if step["event"]["kind"] == "startup" {
                    step["batch"]["messages"]
                        .as_array_mut()
                        .unwrap()
                        .insert(0, serde_json::from_str(FORM).unwrap());
                }
                assert_eq!(actual, step["batch"]);
            }
        }
        // SAFETY: The owner closes the live handle once after the final dispatch.
        unsafe { tertium_ios_close(handle) };
    }

    #[test]
    fn responses_outlive_repeated_handle_turnover() {
        // Keep both response kinds across close and subsequent opens to expose buffer reuse.
        let startup = c"{\"kind\":\"startup\",\"path\":\"/\",\"foreground\":true}";
        let mut responses = Vec::new();
        for registration in 1..=256 {
            let mut id = 0;
            // SAFETY: Each open has writable ID storage and a static callback.
            let handle = unsafe { into_handle(open, registration, Some(ignore_wake), &mut id) };
            assert!(!handle.is_null());
            assert_eq!(id, 7);
            // SAFETY: Only this thread uses the handle. Both inputs are static C strings.
            let (batch, rejection) = unsafe {
                let batch = tertium_ios_dispatch(handle, startup.as_ptr());
                let rejection = tertium_ios_dispatch(handle, c"{}".as_ptr());
                tertium_ios_close(handle);
                (batch, rejection)
            };
            assert!(!batch.is_null() && !rejection.is_null());
            responses.push((batch, rejection));
        }
        for (batch, rejection) in responses.into_iter().rev() {
            // SAFETY: Each non-null response owns a C string independent of its handle.
            unsafe {
                assert_eq!(CStr::from_ptr(rejection), c"{\"rejected\":true}");
                tertium_ios_free(rejection);
                let value: Value =
                    serde_json::from_slice(CStr::from_ptr(batch).to_bytes()).unwrap();
                tertium_ios_free(batch);
                assert_eq!(value["sequence"], 1);
                assert_eq!(value["sessionId"], 7);
            }
        }
    }

    #[test]
    fn checks_open_and_worker_registration() {
        // A generated opener gets a thread-safe scheduler, not a reference to the handle.
        let mut id = 0;
        // SAFETY: Null arguments are allowed. Otherwise the slot is writable and notify is static.
        unsafe {
            assert!(into_handle(open, 0, Some(notify), &mut id).is_null());
            assert!(into_handle(open, 1, None, &mut id).is_null());
            assert!(into_handle(open, 1, Some(notify), ptr::null_mut()).is_null());
            assert!(tertium_ios_dispatch(ptr::null_mut(), c"{}".as_ptr()).is_null());
            tertium_ios_close(ptr::null_mut());
            tertium_ios_free(ptr::null_mut());
        }
        let mut late_wake = None;
        // SAFETY: The ID slot is writable and notify only stores an atomic ID, even after close.
        let handle = unsafe {
            into_handle(
                |wake| {
                    late_wake = Some(wake.clone());
                    let worker = wake.clone();
                    std::thread::spawn(move || worker()).join().unwrap();
                    open(wake)
                },
                u64::MAX,
                Some(notify),
                &mut id,
            )
        };
        assert_eq!(NOTIFIED.load(Ordering::SeqCst), u64::MAX);
        assert!(!handle.is_null());
        // SAFETY: The owner passes a permitted null event, then consumes the handle once.
        unsafe {
            assert!(tertium_ios_dispatch(handle, ptr::null()).is_null());
            tertium_ios_close(handle);
        }

        // Simulate a worker that already acquired the scheduler before close.
        NOTIFIED.store(0, Ordering::SeqCst);
        let worker = late_wake.unwrap();
        std::thread::spawn(move || worker()).join().unwrap();
        assert_eq!(NOTIFIED.load(Ordering::SeqCst), u64::MAX);
    }
}

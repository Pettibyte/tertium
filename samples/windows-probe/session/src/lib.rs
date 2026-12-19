//! Shared application root. Run `ttm check` to generate the page modules.

/// This example needs no shared session data.
pub type App = ();

/// Additional packages beyond the standard controls.
pub fn catalogs() -> Vec<tertium::Value> {
    vec![]
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

/// The Windows host loads this cdylib through tertium_windows.h. The export
/// mirrors the Apple targets' `tertium_ios_open`; the Phase 5 generator will
/// emit it for generated apps, so the hand-wiring here records the drift risk.
#[cfg(windows)]
mod windows {
    /// # Safety
    /// `session_id` must be writable. Wake must remain callable after close.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn tertium_windows_open(
        registration: u64,
        wake: Option<extern "C" fn(u64)>,
        session_id: *mut u32,
    ) -> *mut tertium::TertiumAppSession {
        // SAFETY: open_with documents the same caller contract; the factory is the
        // generated compiled-session opener for this app.
        tertium_windows_bridge::open_with(super::__tertium_open_compiled_session, registration, wake, session_id)
    }
}

#[cfg(test)]
mod host_loop_tests {
    /// The host event loop must mount, attach, and pass the validation action,
    /// exactly as hosts/windows/Host drives it over the C ABI.
    #[test]
    fn action_round_trip_reaches_the_page() {
        let wake = std::sync::Arc::new(|| {});
        let mut session = super::__tertium_open_compiled_session(wake).unwrap();
        let startup = session
            .dispatch_json(r#"{"kind":"startup","path":"/","foreground":true}"#)
            .expect("startup batch");
        let value: serde_json::Value = serde_json::from_str(&startup).unwrap();
        println!("startup mount: {}", value["mount"]);
        let pid = value["mount"]["pageInstanceId"].as_u64().expect("page instance");
        let attached = session
            .dispatch_json(&format!(r#"{{"kind":"attached","pageInstanceId":{pid}}}"#))
            .expect("attached batch");
        assert!(!attached.contains("rejected"), "attached rejected: {attached}");
        let action = session.dispatch_json(&format!(
            r#"{{"kind":"action","pageInstanceId":{pid},"name":"check_reference","surfaceId":"validation_form","sourceComponentId":"submit","context":{{"reference":"AB"}}}}"#
        ));
        match action {
            Ok(batch) => println!("action batch: {batch}"),
            Err(error) => panic!("action rejected: {error:?}"),
        }
    }
}

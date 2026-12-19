//! Shared application root. Run `ttm check` to generate the page modules.

/// This example needs no shared session data.
pub type App = ();

/// Additional packages beyond the standard controls.
pub fn catalogs() -> Vec<tertium::Value> {
    vec![]
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

// The generated registry exports `tertium_windows_open` for this Windows
// target (see crates/tertium-compiler/src/generate.rs), and `ttm build windows`
// loads this cdylib through the generated WinUI host.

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

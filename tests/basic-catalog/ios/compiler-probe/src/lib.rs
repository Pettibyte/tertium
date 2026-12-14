//! Disposable probe library for basic-catalog compiler acceptance.

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

/// Probe app state carries no domain data.
#[derive(Default)]
pub struct App {}

/// The probe relies only on the built-in basic catalog.
pub fn catalogs() -> Vec<serde_json::Value> {
    vec![]
}
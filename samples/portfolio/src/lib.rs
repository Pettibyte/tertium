//! Portfolio fixture and app-owned locale shared by the two pages.

mod controls;
mod locale;
mod portfolio;

/// The selected language follows navigation within one session.
#[derive(Default)]
pub struct App {
    locale: locale::Locale,
}

/// Add the portfolio plot alongside the standard Tertium controls.
pub fn catalogs() -> Vec<serde_json::Value> {
    vec![controls::catalog()]
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

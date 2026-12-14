//! Shared application root. Run `ttm check` to generate the page modules.

/// This example needs no shared session data.
pub type App = ();

/// Additional packages beyond the standard controls.
pub fn catalogs() -> Vec<tertium::Value> {
    vec![]
}

include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/pages.rs"));

#[cfg(test)]
mod tests;

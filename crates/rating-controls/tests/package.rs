//! Check the public declaration API from a consumer crate, not the built-in controls.

use std::path::Path;
use tertium::json;

#[test]
fn rating_is_self_contained() {
    // A macro must use the calling package's directory, not the macro crate's.
    let package = rating_controls::catalog();
    let root = Path::new(package["root"].as_str().unwrap());
    assert_eq!(root, Path::new(env!("CARGO_MANIFEST_DIR")));
    let rating = &package["components"]["Rating"];
    assert_eq!(rating["bindings"], json!({"value":"number"}));
    assert_eq!(rating["events"], json!({"actions":{"value":"number"}}));
    for target in ["web", "ios", "macos"] {
        let path = Path::new(rating["implementations"][target].as_str().unwrap());
        assert!(path.is_relative() && root.join(path).is_file());
    }
    assert_eq!(
        package["catalog"]["components"].as_object().unwrap().len(),
        1
    );
}

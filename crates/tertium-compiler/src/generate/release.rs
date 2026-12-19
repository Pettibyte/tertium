//! Match the resolved Cargo graph to the checkout that supplies generated hosts.
//! This development CLI packages local path dependencies, not independent host SDKs.
use super::CHECKOUT;
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use tertium_compiler::Project;

#[derive(Deserialize)]
struct Graph {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    version: String,
    manifest_path: PathBuf,
}

/// Inspect the actual resolved versions, including transitive and target dependencies.
pub(super) fn check(project: &Project) -> Result<(), String> {
    let output = Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .current_dir(&project.root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let graph: Graph = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let checkout = Path::new(CHECKOUT)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    matched(&checkout, &graph.packages, &project.targets)
}

// Check every copy. A valid direct dependency cannot excuse another incompatible one.
fn matched(checkout: &Path, packages: &[Package], targets: &[String]) -> Result<(), String> {
    let release = env!("CARGO_PKG_VERSION");
    // The third element is the manifest targets that make the package required;
    // `None` means the package is always required.
    for (name, source, required_for) in [
        ("tertium", "crates/tertium", None),
        ("tertium-macros", "crates/tertium-macros", None),
        ("tertium-session", "crates/tertium-session", None),
        ("tertium-controls", "crates/tertium-controls", None),
        (
            "tertium-control-macros",
            "crates/tertium-control-macros",
            None,
        ),
        ("tertium-web-bridge", "hosts/web/bridge", Some(&["web"][..])),
        (
            "tertium-bridge",
            "hosts/bridge",
            Some(&["ios", "macos"][..]),
        ),
        (
            "tertium-windows-bridge",
            "hosts/windows/bridge",
            Some(&["windows"][..]),
        ),
    ] {
        let expected = checkout.join(source).join("Cargo.toml");
        let mut found = false;
        for pkg in packages.iter().filter(|pkg| pkg.name == name) {
            // Cargo reports manifest paths in a platform-dependent form; on
            // Windows they may lack the `\\?\` prefix that canonicalize adds.
            // Normalize both sides so a plain path never reads as a second
            // checkout. Unreadable paths keep their reported form.
            let actual = pkg
                .manifest_path
                .canonicalize()
                .unwrap_or_else(|_| pkg.manifest_path.clone());
            if pkg.version != release || actual != expected {
                return Err(format!(
                    "Mixed Tertium build: {name} {} at {}. Use {release} from {}",
                    pkg.version,
                    pkg.manifest_path.display(),
                    expected.display()
                ));
            }
            found = true;
        }
        if !found
            && required_for.is_none_or(|ts| ts.iter().any(|t| targets.iter().any(|s| s == t)))
        {
            return Err(format!("Missing {name} from {}", expected.display()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_second_checkout_or_an_old_release() {
        // Check version and identity independently.
        let root = Path::new("checkout");
        for (version, path) in [(env!("CARGO_PKG_VERSION"), "other"), ("0.0.0", "checkout")] {
            let pkg = Package {
                name: "tertium".into(),
                version: version.into(),
                manifest_path: Path::new(path).join("crates/tertium/Cargo.toml"),
            };
            assert!(
                matched(root, &[pkg], &[])
                    .unwrap_err()
                    .contains("Mixed Tertium")
            );
        }
    }
}

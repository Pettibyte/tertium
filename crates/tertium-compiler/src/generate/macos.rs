//! Generate a macOS app from the same checked registry as the Web host.
//!
//! Mirrors the iOS generator: the same shared shell sources and matched-build
//! C ABI bridge, linked against a Tier 1 darwin Rust static library. The app
//! runs directly on the host; there is no Simulator step.

use super::{CHECKOUT, command, write};
use std::{fs, path::Path};
use tertium_compiler::Project;

/// Build a macOS app. Device signing and notarization stay out of scope.
pub(crate) fn build(root: &Path, project: &Project) -> Result<(), String> {
    // Refuse features that the first native host cannot deliver yet.
    let Some(bundle_id) = project.macos_bundle_id.as_deref() else {
        return Err("tertium.json needs macos.bundleId".into());
    };
    if !project.pages.iter().any(|page| page.route == "/") {
        return Err("the macOS build needs an index page at /".into());
    }
    let apple_id = std::env::var("TERTIUM_APPLE_APPLICATION_IDENTIFIER").ok();
    let links = super::ios::link_files(project, bundle_id, apple_id.as_deref(), "macOS")?;
    if !cfg!(target_os = "macos") {
        return Err("the macOS build needs macOS with Xcode".into());
    }
    // Tier 1 darwin targets replace the iOS Simulator targets; no Simulator exists.
    let (target, arch) = match std::env::consts::ARCH {
        "x86_64" => ("x86_64-apple-darwin", "x86_64"),
        "aarch64" => ("aarch64-apple-darwin", "arm64"),
        _ => return Err("unsupported macOS host architecture".into()),
    };
    let generated = root.join(".tertium");
    let macos = generated.join("hosts/macos");
    let xcode_project = "TertiumApp.xcodeproj";
    let checkout = Path::new(CHECKOUT);
    // Keep the generic host independent of package names and paths. The shared
    // shell lives in hosts/apple; the platform-neutral bridge lives in hosts/bridge.
    for (source, output) in [
        ("hosts/apple/Sources/GeneratedApp.swift", "GeneratedApp.swift"),
        ("hosts/apple/Sources/NativeSession.swift", "NativeSession.swift"),
        ("hosts/apple/Sources/SessionEvents.swift", "SessionEvents.swift"),
        ("hosts/apple/Sources/ControlRegistry.swift", "ControlRegistry.swift"),
        ("hosts/apple/Sources/HostRequests.swift", "HostRequests.swift"),
        ("hosts/apple/Sources/NativeTheme.swift", "NativeTheme.swift"),
        ("hosts/bridge/tertium_ios.h", "tertium_ios.h"),
        (
            "hosts/apple/Package.resolved",
            "TertiumApp.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
        ),
    ] {
        let source = checkout.join(source);
        let bytes =
            fs::read_to_string(&source).map_err(|err| format!("{}: {err}", source.display()))?;
        write(&macos.join(output), &bytes)?;
    }
    let project_file = super::ios::controls(
        &macos,
        &project.controls,
        "macos",
        "macOS",
        include_str!("../../templates/macos/project.pbxproj"),
    )?;
    write(
        &macos.join("tertium-drawer.json"),
        &serde_json::to_string(&project.drawer).map_err(|err| err.to_string())?,
    )?;
    write(
        &macos.join("tertium-theme.json"),
        &serde_json::to_string(&project.theme).map_err(|err| err.to_string())?,
    )?;
    write(
        &macos.join(xcode_project).join("project.pbxproj"),
        &project_file,
    )?;

    // Keep the native archive out of the host build and use the host's darwin architecture.
    let cargo_dir = macos.join("rust");
    let cargo_dir = cargo_dir
        .to_str()
        .ok_or("The macOS build path must be UTF-8")?;
    command(
        root,
        "cargo",
        &[
            "rustc",
            "--locked",
            "--lib",
            "--release",
            "--target",
            target,
            "--target-dir",
            cargo_dir,
            "--crate-type",
            "staticlib",
        ],
    )?;
    let archive = format!("TERTIUM_RUST_ARCHIVE={cargo_dir}/{target}/release/libtertium_app.a");
    let bundle = format!("PRODUCT_BUNDLE_IDENTIFIER={bundle_id}");
    let display_name = format!("INFOPLIST_KEY_CFBundleDisplayName={}", project.name);
    let arch = format!("ARCHS={arch}");
    command(
        &macos,
        "xcodebuild",
        &[
            "-project",
            xcode_project,
            "-scheme",
            "TertiumApp",
            "-configuration",
            "Debug",
            "-destination",
            "generic/platform=macOS",
            "-derivedDataPath",
            "build",
            "-jobs",
            "2",
            "-onlyUsePackageVersionsFromResolvedFile",
            "-skipPackagePluginValidation",
            "-skipMacroValidation",
            // Ad-hoc signing needs no developer account and keeps the app runnable.
            "CODE_SIGN_IDENTITY=-",
            "CODE_SIGN_STYLE=Manual",
            &archive,
            &bundle,
            &display_name,
            &arch,
            "build",
        ],
    )?;
    let product = macos.join("build/Build/Products/Debug/TertiumApp.app");
    let dist = root.join("dist/macos/TertiumApp.app");
    if dist.exists() {
        fs::remove_dir_all(&dist).map_err(|err| format!("{}: {err}", dist.display()))?;
    }
    let product = product
        .to_str()
        .ok_or("The macOS product path must be UTF-8")?;
    let dist = dist.to_str().ok_or("The macOS output path must be UTF-8")?;
    command(root, "ditto", &[product, dist])?;
    let entitlement = macos.join("TertiumApp.entitlements");
    let association = root.join("dist/macos/.well-known/apple-app-site-association");
    if let Some((plist, aasa)) = links {
        // Export signing and hosting inputs. A local build does not exercise association.
        write(&entitlement, &plist)?;
        write(&association, &aasa)?;
    } else {
        for file in [&entitlement, &association] {
            if let Err(err) = fs::remove_file(file)
                && err.kind() != std::io::ErrorKind::NotFound
            {
                return Err(format!("{}: {err}", file.display()));
            }
        }
    }
    println!("macOS app: dist/macos/TertiumApp.app");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;
    use tertium_compiler::ControlPackage;

    struct Scratch(std::path::PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn macos_controls_carry_macos_implementations() {
        // The shared shell needs the macOS key even when an iOS key exists.
        let dir = Scratch(
            std::env::temp_dir().join(format!("ttm-macos-controls-{}", std::process::id())),
        );
        fs::create_dir_all(&dir.0).unwrap();
        let catalog_path = dir.0.join("catalog.json");
        fs::write(&catalog_path, r#"{"catalogId":"test"}"#).unwrap();
        let source = dir.0.join("Controls.swift");
        fs::write(&source, "// factory").unwrap();
        let package = ControlPackage {
            catalog_id: "test".into(),
            catalog_path,
            components: BTreeMap::from([(
                "A".into(),
                serde_json::from_value(json!({
                    "implementations": {"ios": source, "macos": source}
                }))
                .unwrap(),
            )]),
        };
        let project = super::super::ios::controls(
            &dir.0,
            std::slice::from_ref(&package),
            "macos",
            "macOS",
            include_str!("../../templates/macos/project.pbxproj"),
        )
        .unwrap();
        assert!(!project.contains("/* CONTROL_"));
        assert!(project.contains("SDKROOT = macosx"));
        let mut missing = package;
        missing
            .components
            .get_mut("A")
            .unwrap()
            .implementations
            .remove("macos");
        assert!(
            super::super::ios::controls(
                &dir.0,
                &[missing],
                "macos",
                "macOS",
                include_str!("../../templates/macos/project.pbxproj"),
            )
            .unwrap_err()
            .contains("needs a macOS Swift implementation")
        );
    }

    #[test]
    fn macos_link_files_name_the_platform() {
        // Association files mirror iOS; only the platform wording differs.
        let root = Scratch(std::env::temp_dir().join(format!("ttm-macos-links-{}", std::process::id())));
        let page = root.0.join("app/approvals");
        fs::create_dir_all(&page).unwrap();
        fs::write(page.join("[requestId].t.json"), "{}").unwrap();
        fs::write(page.join("[requestId].t.rs"), "").unwrap();
        fs::write(root.0.join("tertium.json"), r#"{"name":"Links","targets":["macos"],"macos":{"bundleId":"org.tertium.links"},"links":{"origin":"https://approvals.example.com"}}"#).unwrap();
        let project = tertium_compiler::discover(&root.0).unwrap();
        let bundle = "org.tertium.links";
        let error = super::super::ios::link_files(&project, bundle, None, "macOS")
            .unwrap_err()
            .to_string();
        assert!(error.contains("macOS links need TERTIUM_APPLE_APPLICATION_IDENTIFIER"));
        let (plist, json) =
            super::super::ios::link_files(&project, bundle, Some("ABCDE12345.org.tertium.links"), "macOS")
                .unwrap()
                .unwrap();
        assert!(plist.contains("applinks:approvals.example.com"));
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            json["applinks"]["details"][0]["appIDs"][0],
            "ABCDE12345.org.tertium.links"
        );
    }

    #[test]
    fn gates_fire_before_the_host_check() {
        // Both gate errors must fire on any host, before the Xcode requirement.
        let root = Scratch(
            std::env::temp_dir().join(format!("ttm-macos-gates-{}", std::process::id())),
        );
        fs::create_dir_all(root.0.join("app")).unwrap();
        // The gate order is bundle id, index page, then the host requirement.
        fs::write(root.0.join("app/index.t.json"), "{}").unwrap();
        fs::write(root.0.join("app/index.t.rs"), "").unwrap();
        fs::write(
            root.0.join("tertium.json"),
            r#"{"name":"Gates","targets":["web"]}"#,
        )
        .unwrap();
        let project = tertium_compiler::discover(&root.0).unwrap();
        assert!(
            build(&root.0, &project)
                .unwrap_err()
                .contains("macos.bundleId")
        );
        fs::write(
            root.0.join("tertium.json"),
            r#"{"name":"Gates","targets":["macos"],"macos":{"bundleId":"org.tertium.gates"}}"#,
        )
        .unwrap();
        fs::remove_file(root.0.join("app/index.t.json")).unwrap();
        fs::remove_file(root.0.join("app/index.t.rs")).unwrap();
        fs::write(root.0.join("app/settings.t.json"), "{}").unwrap();
        fs::write(root.0.join("app/settings.t.rs"), "").unwrap();
        let project = tertium_compiler::discover(&root.0).unwrap();
        assert!(
            build(&root.0, &project)
                .unwrap_err()
                .contains("index page at /")
        );
        // A non-macOS host must refuse before invoking any build tool.
        #[cfg(not(target_os = "macos"))]
        {
            fs::write(root.0.join("app/index.t.json"), "{}").unwrap();
            fs::write(root.0.join("app/index.t.rs"), "").unwrap();
            let project = tertium_compiler::discover(&root.0).unwrap();
            assert!(
                build(&root.0, &project)
                    .unwrap_err()
                    .contains("needs macOS with Xcode")
            );
        }
    }
}
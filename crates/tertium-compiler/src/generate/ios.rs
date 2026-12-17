//! Generate a Simulator app from the same checked registry as the Web host.
//!
//! The control and link helpers here are shared with the macOS generator;
//! only the build steps below are platform-specific.

use super::{CHECKOUT, command, write};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, path::Path};
use tertium_compiler::{ControlPackage, Project};

/// Build an iOS Simulator app. Device signing is a separate gate.
pub(crate) fn build(root: &Path, project: &Project) -> Result<(), String> {
    // Refuse features that the first native host cannot deliver yet.
    let Some(bundle_id) = project.ios_bundle_id.as_deref() else {
        return Err("tertium.json needs ios.bundleId".into());
    };
    if !project.pages.iter().any(|page| page.route == "/") {
        return Err("the iOS build needs an index page at /".into());
    }
    let apple_id = std::env::var("TERTIUM_APPLE_APPLICATION_IDENTIFIER").ok();
    let links = link_files(project, bundle_id, apple_id.as_deref(), "iOS")?;
    if !cfg!(target_os = "macos") {
        return Err("the iOS build needs macOS with Xcode".into());
    }
    let (target, arch) = match std::env::consts::ARCH {
        "x86_64" => ("x86_64-apple-ios", "x86_64"),
        "aarch64" => ("aarch64-apple-ios-sim", "arm64"),
        _ => return Err("unsupported iOS Simulator host architecture".into()),
    };
    let generated = root.join(".tertium");
    let ios = generated.join("hosts/ios");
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
        write(&ios.join(output), &bytes)?;
    }
    let project_file = controls(
        &ios,
        &project.controls,
        "ios",
        "iOS",
        include_str!("../../templates/ios/project.pbxproj"),
    )?;
    write(
        &ios.join("tertium-drawer.json"),
        &serde_json::to_string(&project.drawer).map_err(|err| err.to_string())?,
    )?;
    write(
        &ios.join("tertium-theme.json"),
        &serde_json::to_string(&project.theme).map_err(|err| err.to_string())?,
    )?;
    write(
        &ios.join(xcode_project).join("project.pbxproj"),
        &project_file,
    )?;

    // Keep the native archive out of the host build and use the host's Simulator architecture.
    let cargo_dir = ios.join("rust");
    let cargo_dir = cargo_dir
        .to_str()
        .ok_or("The iOS build path must be UTF-8")?;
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
        &ios,
        "xcodebuild",
        &[
            "-project",
            xcode_project,
            "-scheme",
            "TertiumApp",
            "-configuration",
            "Debug",
            "-destination",
            "generic/platform=iOS Simulator",
            "-derivedDataPath",
            "build",
            "-jobs",
            "2",
            "-onlyUsePackageVersionsFromResolvedFile",
            "-skipPackagePluginValidation",
            "-skipMacroValidation",
            &archive,
            &bundle,
            &display_name,
            &arch,
            "build",
        ],
    )?;
    let product = ios.join("build/Build/Products/Debug-iphonesimulator/TertiumApp.app");
    let dist = root.join("dist/ios/TertiumApp.app");
    if dist.exists() {
        fs::remove_dir_all(&dist).map_err(|err| format!("{}: {err}", dist.display()))?;
    }
    let product = product
        .to_str()
        .ok_or("The iOS product path must be UTF-8")?;
    let dist = dist.to_str().ok_or("The iOS output path must be UTF-8")?;
    command(root, "ditto", &[product, dist])?;
    let entitlement = ios.join("TertiumApp.entitlements");
    let association = root.join("dist/ios/.well-known/apple-app-site-association");
    if let Some((plist, aasa)) = links {
        // Export signing and hosting inputs. Simulator builds do not exercise association.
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
    println!("iOS Simulator app: dist/ios/TertiumApp.app");
    Ok(())
}

// Swift validates each component as a standalone schema. Its node resolver also
// needs nested properties inline to produce live bindings, not raw dictionaries.
pub(super) fn inline_local_refs(
    node: &mut Value,
    catalog: &Value,
    stack: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(pointer) = node
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|s| s.strip_prefix('#'))
    {
        // Only inline the generator's pure local references. Keep upstream A2UI
        // references intact: the SDK uses those to identify DynamicString etc.
        if node.as_object().unwrap().len() != 1 || stack.iter().any(|p| p == pointer) {
            return Err(format!("unsupported or recursive schema reference #{pointer}"));
        }
        let resolved = catalog
            .pointer(pointer)
            .ok_or_else(|| format!("missing schema reference #{pointer}"))?;
        stack.push(pointer.to_owned());
        *node = resolved.clone();
        inline_local_refs(node, catalog, stack)?;
        stack.pop();
    } else {
        match node {
            Value::Object(fields) => {
                for field in fields.values_mut() {
                    inline_local_refs(field, catalog, stack)?;
                }
            }
            Value::Array(items) => {
                for item in items {
                    inline_local_refs(item, catalog, stack)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// Each package file declares a view factory named after its Swift file stem. Keep
// arbitrary catalog names in JSON and emit only validated identifiers into Swift.
// `key` selects the implementations map entry; `label` names the platform in
// errors; `template` is the platform's Xcode project template.
pub(super) fn controls(
    dir: &Path,
    packages: &[ControlPackage],
    key: &str,
    label: &str,
    template: &str,
) -> Result<String, String> {
    let article = if label == "iOS" { "an" } else { "a" };
    let mut catalogs = Vec::new();
    let mut sources = BTreeMap::new();
    let mut factories = Vec::new();
    let mut objects = String::new();
    let mut references = String::new();
    let mut builds = String::new();
    for package in packages {
        let path = &package.catalog_path;
        let mut catalog: Value = serde_json::from_slice(
            &fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?,
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        let mut components = catalog["components"].clone();
        inline_local_refs(&mut components, &catalog, &mut Vec::new())?;
        catalog["components"] = components;
        let mut entries = BTreeMap::new();
        for (name, component) in &package.components {
            let source = component.implementations.get(key).ok_or_else(|| {
                format!(
                    "{}: {name} needs {article} {label} Swift implementation",
                    package.catalog_id
                )
            })?;
            let stem = source
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            if source.extension().and_then(|s| s.to_str()) != Some("swift")
                || !stem.starts_with(|c: char| c.is_ascii_alphabetic())
                || !stem.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            {
                return Err(format!(
                    "{}: expected a Swift factory file such as Controls.swift",
                    source.display()
                ));
            }
            if let Some((previous, index)) = sources.get(stem) {
                if previous != &source {
                    return Err(format!("duplicate Swift factory {stem}"));
                }
                entries.insert(name, *index);
                continue;
            }
            // Copy once and give each compilation unit a unique, generated Xcode name.
            let index = factories.len();
            sources.insert(stem, (source, index));
            entries.insert(name, index);
            factories.push(format!("{stem}.view"));
            let filename = format!("ControlSource{index}.swift");
            let text =
                fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
            write(&dir.join(&filename), &text)?;
            let file = format!("C1{index:022X}");
            let build = format!("C2{index:022X}");
            objects.push_str(&format!("{file} = {{isa = PBXFileReference; lastKnownFileType = sourcecode.swift; path = {filename}; sourceTree = \"<group>\";}};\n        {build} = {{isa = PBXBuildFile; fileRef = {file};}};\n        "));
            references.push_str(&format!("{file}, "));
            builds.push_str(&format!("{build}, "));
        }
        catalogs.push(json!({"catalog":catalog,"entries":entries}));
    }
    write(
        &dir.join("control-catalogs.json"),
        &Value::Array(catalogs).to_string(),
    )?;
    let registry = format!(
        r#"// Generated package entry points. See ControlRegistry for schema loading.
import A2UICore
import A2UISwiftUI

@MainActor enum GeneratedControls {{
    static func load() throws -> [Catalog<ComponentImplementation>] {{
        // Factory indices correspond to control-catalogs.json.
        try ControlRegistry.load([{}])
    }}
}}
"#,
        factories.join(", ")
    );
    write(&dir.join("GeneratedControls.swift"), &registry)?;
    Ok(template
        .replace("/* CONTROL_OBJECTS */", objects.trim_end())
        .replace("/* CONTROL_REFERENCES */", &references)
        .replace("/* CONTROL_SOURCES */", &builds))
}

// Produce only the associated-domain declaration and the site's Apple association file.
pub(super) fn link_files(
    project: &Project,
    bundle: &str,
    apple_id: Option<&str>,
    platform: &str,
) -> Result<Option<(String, String)>, String> {
    let Some(origin) = project.link_origin.as_deref() else {
        return Ok(None);
    };
    let error = || {
        format!(
            "{}: {platform} links need TERTIUM_APPLE_APPLICATION_IDENTIFIER in TEAMID.{bundle} form",
            project.root.join("tertium.json").display()
        )
    };
    let id = apple_id.ok_or_else(error)?;
    let (team, suffix) = id.split_once('.').ok_or_else(error)?;
    if suffix != bundle
        || team.len() != 10
        || !team
            .bytes()
            .all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit())
    {
        return Err(error());
    }
    let domain = origin
        .strip_prefix("https://")
        .unwrap_or("")
        .trim_end_matches('/');
    if !domain.contains('.')
        || !domain
            .bytes()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, b'.' | b'-'))
    {
        return Err(format!(
            "{}: {platform} links need an HTTPS domain without a port",
            project.root.join("tertium.json").display()
        ));
    }
    let plist = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\"><dict><key>com.apple.developer.associated-domains</key><array><string>applinks:{domain}</string></array></dict></plist>\n"
    );
    let components: Vec<_> = project
        .pages
        .iter()
        .map(|page| {
            let path = page
                .route
                .split('/')
                .map(|segment| {
                    if segment.starts_with('[') {
                        "*"
                    } else {
                        segment
                    }
                })
                .collect::<Vec<_>>()
                .join("/");
            serde_json::json!({"/": path})
        })
        .collect();
    let aasa =
        serde_json::json!({"applinks": {"details": [{"appIDs": [id], "components": components}]}});
    Ok(Some((
        plist,
        serde_json::to_string_pretty(&aasa).map_err(|err| err.to_string())?,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swift_receives_nested_properties_and_upstream_binding_roles() {
        // A reference can validate successfully yet leave the Swift view without actions.
        let reference = json!({"$ref":"#/$defs/Choice"});
        let label = json!({"$ref":"common_types.json#/$defs/DynamicString"});
        let catalog = json!({"$defs":{"Choice":{"properties":{"label":label}}}});
        let mut actions = json!({"items":reference});
        inline_local_refs(&mut actions, &catalog, &mut Vec::new()).unwrap();
        assert_eq!(actions["items"]["properties"]["label"], label);
        let recursive = json!({"$defs":{"Choice":reference}});
        assert!(inline_local_refs(&mut reference.clone(), &recursive, &mut Vec::new()).is_err());
    }

    #[test]
    fn links_each_swift_source_once_and_indexes_its_components() {
        // Exercise the generator on Linux without invoking Xcode or requiring a simulator.
        let ios = std::env::temp_dir().join(format!("ttm-ios-controls-{}", std::process::id()));
        fs::create_dir_all(&ios).unwrap();
        let catalog_path = ios.join("catalog.json");
        fs::write(&catalog_path, r#"{"catalogId":"test"}"#).unwrap();
        let mut package = ControlPackage {
            catalog_id: "test".into(),
            catalog_path,
            components: BTreeMap::new(),
        };
        for (name, file) in [("A", "First"), ("B", "First"), ("C", "Second")] {
            let path = ios.join(format!("{file}.swift"));
            fs::write(&path, format!("// {file}")).unwrap();
            package.components.insert(
                name.into(),
                serde_json::from_value(json!({"implementations":{"ios":path}})).unwrap(),
            );
        }
        let project = controls(
            &ios,
            std::slice::from_ref(&package),
            "ios",
            "iOS",
            include_str!("../../templates/ios/project.pbxproj"),
        )
        .unwrap();
        let registry = fs::read_to_string(ios.join("GeneratedControls.swift")).unwrap();
        assert!(registry.contains("[First.view, Second.view]"));
        assert_eq!(project.matches("path = ControlSource").count(), 2);
        assert!(!project.contains("/* CONTROL_"));
        assert_eq!(
            fs::read_to_string(ios.join("ControlSource1.swift")).unwrap(),
            "// Second"
        );
        let metadata: Value =
            serde_json::from_slice(&fs::read(ios.join("control-catalogs.json")).unwrap()).unwrap();
        assert_eq!(metadata[0]["entries"], json!({"A":0,"B":0,"C":1}));
        package
            .components
            .get_mut("A")
            .unwrap()
            .implementations
            .clear();
        assert!(
            controls(&ios, &[package], "ios", "iOS", include_str!("../../templates/ios/project.pbxproj"))
                .unwrap_err()
                .contains("needs an iOS Swift implementation")
        );
        fs::remove_dir_all(ios).unwrap();
    }

    #[test]
    fn generates_link_files_from_checked_routes_and_team_id() {
        // This checks file contents, not association with an installed app.
        let root = std::env::temp_dir().join(format!("ttm-ios-links-{}", std::process::id()));
        let page = root.join("app/approvals");
        fs::create_dir_all(&page).unwrap();
        fs::write(page.join("[requestId].t.json"), "{}").unwrap();
        fs::write(page.join("[requestId].t.rs"), "").unwrap();
        fs::write(root.join("tertium.json"), r#"{"name":"Links","targets":["ios"],"ios":{"bundleId":"org.tertium.links"},"links":{"origin":"https://approvals.example.com"}}"#).unwrap();
        let project = tertium_compiler::discover(&root).unwrap();
        let bundle = "org.tertium.links";
        assert!(
            link_files(&project, bundle, None, "iOS")
                .unwrap_err()
                .contains("tertium.json")
        );
        assert!(link_files(&project, bundle, Some("ABCDE12345.wrong.bundle"), "iOS").is_err());
        let (plist, json) =
            link_files(&project, bundle, Some("ABCDE12345.org.tertium.links"), "iOS")
                .unwrap()
                .unwrap();
        assert!(plist.contains("applinks:approvals.example.com"));
        let json: Value = serde_json::from_str(&json).unwrap();
        let details = &json["applinks"]["details"][0];
        assert_eq!(details["appIDs"][0], "ABCDE12345.org.tertium.links");
        assert_eq!(details["components"][0]["/"], "/approvals/*");
        fs::remove_dir_all(root).unwrap();
    }
}

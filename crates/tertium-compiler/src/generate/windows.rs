//! Generate the unpackaged WinUI 3 host for a checked app.
//!
//! The host is a thin shell over the app's session DLL: it copies the shared
//! shell from `hosts/windows/Host`, renders the project file against the app's
//! own `x86_64-pc-windows-msvc` release DLL, builds both, and publishes the
//! runnable app under `dist/windows`. The session crate exports
//! `tertium_windows_open` from the generated registry, so this module emits no
//! session code itself.

use super::{CHECKOUT, command, write};
use std::{fs, path::Path};
use tertium_compiler::{ControlPackage, Project};

/// The renderer is consumed in place from the standalone sibling checkout
/// (`../a2ui-winui`); a missing checkout fails the MSBuild build.
const RENDERER_PROJECT: &str = "a2ui-winui/src/A2UI.WinUI.csproj";

/// Build the unpackaged WinUI 3 host for a checked app.
pub(crate) fn build(root: &Path, project: &Project) -> Result<(), String> {
    if !project.pages.iter().any(|page| page.route == "/") {
        return Err("the Windows build needs an index page at /".into());
    }
    if !cfg!(target_os = "windows") {
        return Err("the Windows build needs Windows".into());
    }
    let host = emit(root, project)?;
    // The session DLL is the app's own cdylib, built with the matched toolchain.
    command(
        root,
        "cargo",
        &[
            "build",
            "--locked",
            "--lib",
            "--release",
            "--target",
            "x86_64-pc-windows-msvc",
        ],
    )?;
    command(&host, "dotnet", &["build", "-c", "Release"])?;
    // Publish the runnable app under a stable, app-relative path, mirroring
    // the Apple generators' `dist/<platform>` output.
    let product = host.join("bin/Release/net10.0-windows10.0.22621.0/win-x64");
    if !product.is_dir() {
        return Err(format!("missing build product: {}", product.display()));
    }
    copy_dir(&product, &root.join("dist/windows"))?;
    println!("Windows app: dist/windows/TertiumApp.exe");
    Ok(())
}

/// Copy the shared shell and generate the app-specific project, control registry and media policy.
fn emit(root: &Path, project: &Project) -> Result<std::path::PathBuf, String> {
    let host = root.join(".tertium/hosts/windows");
    let checkout = Path::new(CHECKOUT);
    // Keep the generic host independent of package names and paths.
    for file in [
        "App.xaml",
        "App.xaml.cs",
        "MainWindow.xaml",
        "MainWindow.xaml.cs",
        "HostRequests.cs",
        "NativeSession.cs",
        "app.manifest",
        "global.json",
    ] {
        let source = checkout.join("hosts/windows/Host").join(file);
        let bytes =
            fs::read_to_string(&source).map_err(|err| format!("{}: {err}", source.display()))?;
        write(&host.join(file), &bytes)?;
    }
    // The renderer project is consumed in place from the sibling checkout. Bake
    // the absolute path so a missing or moved checkout fails the MSBuild build.
    // MSBuild cannot import a project through a `\\?\` verbatim path, so strip
    // the prefix that canonicalize adds on Windows before writing it.
    let checkout = fs::canonicalize(CHECKOUT).map_err(|err| err.to_string())?;
    let checkout = checkout
        .to_string_lossy()
        .trim_start_matches("\\\\?\\")
        .to_string();
    let renderer = Path::new(&checkout)
        .parent()
        .ok_or("the checkout has no parent directory")?
        .join(RENDERER_PROJECT);
    // Apply the renderer's cross-targeting override to both restore and build from this project.
    let targets = renderer.with_file_name("JsonEverything.targets");
    let targets = targets.to_str().ok_or("the targets path must be UTF-8")?;
    write(
        &host.join("Directory.Build.rsp"),
        &format!(
            r#"-p:ShouldUnsetParentConfigurationAndPlatform=false
-p:CustomBeforeMicrosoftCommonCrossTargetingTargets="{targets}"
-restoreProperty:CustomBeforeMicrosoftCommonCrossTargetingTargets="{targets}"
"#
        ),
    )?;
    let renderer = renderer
        .to_str()
        .ok_or("the renderer path must be UTF-8")?
        .replace('\\', "/");
    let project_file = include_str!("../../templates/windows/TertiumApp.csproj")
        .replace("/* RENDERER */", &renderer);
    write(&host.join("TertiumApp.csproj"), &project_file)?;
    emit_controls(&host, &project.controls)?;
    emit_media(&host, project)?;
    Ok(host)
}

/// The manifest's media policy becomes generated constants. The shell builds
/// the renderer's MediaPolicy from them at startup; an app with no media block
/// gets the fail-closed defaults: no hosts, no any-HTTPS, no disclosure.
fn emit_media(host: &Path, project: &Project) -> Result<(), String> {
    let hosts = if project.media_hosts.is_empty() {
        "    internal static readonly string[] Hosts = [];\n".to_owned()
    } else {
        // Manifest hosts passed compile-time validation: no quotes, escapes or
        // control characters can appear in a C# string literal.
        let entries: String = project
            .media_hosts
            .iter()
            .map(|host| format!("        \"{host}\",\n"))
            .collect();
        format!("    internal static readonly string[] Hosts =\n    [\n{entries}    ];\n")
    };
    let media = format!(
        r#"// Generated media policy. The host builds the renderer's MediaPolicy from these constants.
namespace WindowsHost;

internal static class GeneratedMedia
{{
    /// <summary>Exact hosts the app may load remote media from. Empty blocks all remote media.</summary>
{hosts}
    /// <summary>True when the manifest allows every HTTPS media host.</summary>
    internal const bool AnyHttps = {any_https};

    /// <summary>True when the app discloses media hosts at runtime.</summary>
    internal const bool RuntimeDisclosure = {disclosure};
}}
"#,
        hosts = hosts.trim_end_matches('\n'),
        any_https = project.media_allow_any_https,
        disclosure = project.media_runtime_disclosure
    );
    write(&host.join("GeneratedMedia.cs"), &media)
}

/// Embed each custom document separately. The shell supplies Basic, even with no imports.
fn emit_controls(host: &Path, packages: &[ControlPackage]) -> Result<(), String> {
    // The SDK compiles every .cs file under the project, including stale package sources.
    let sources = host.join("ControlSources");
    if sources.exists() {
        fs::remove_dir_all(&sources).map_err(|e| format!("{}: {e}", sources.display()))?;
    }
    let mut catalogs = String::new();
    for (index, package) in packages.iter().enumerate() {
        let path = &package.catalog_path;
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let catalog: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let declarations = catalog["components"]
            .as_object()
            .ok_or_else(|| format!("{}: expected catalog components", path.display()))?;
        let mut builders = String::new();
        // Walk declarations, not registrations: even an unused component needs a builder.
        for (entry, name) in declarations.keys().enumerate() {
            let context = format!("catalog {:?}, component {name:?}", package.catalog_id);
            let source = package
                .components
                .get(name)
                .and_then(|component| component.implementations.get("windows"))
                .ok_or_else(|| format!("{context}: missing Windows implementation path"))?;
            let unit = format!("Control{index}_{entry}");
            let factory = emit_source(&sources, source, &unit)
                .map_err(|e| format!("{context}: {}: {e}", source.display()))?;
            let name = name.replace('"', "\"\"");
            builders.push_str(&format!(
                "                [@\"{name}\"] = global::{factory}.Build,\n"
            ));
        }
        // A verbatim C# string preserves JSON escapes without relying on output file paths.
        let document = catalog.to_string().replace('"', "\"\"");
        catalogs.push_str(&format!(
            r#"        Catalog.FromJson(JsonNode.Parse(@"{document}")!.AsObject(),
            new Dictionary<string, Func<ComponentNode, FrameworkElement>>
            {{
{builders}            }}),
"#
        ));
    }
    let registry = format!(
        r#"// Generated package registrations. The host adds the Basic catalog.
using System.Text.Json.Nodes;
using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml;

namespace WindowsHost;

internal static class GeneratedControls
{{
    internal static Catalog[] Load() =>
    [
{catalogs}    ];
}}
"#
    );
    write(&host.join("GeneratedControls.cs"), &registry)
}

/// A C# entry point uses a file-scoped namespace and a static Build method on the file's namesake.
fn emit_source(dir: &Path, source: &Path, unit: &str) -> Result<String, String> {
    // Only validated identifiers enter generated C# references.
    let identifier = |part: &str| {
        part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && part.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
    };
    let stem = source
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if source.extension().and_then(|s| s.to_str()) != Some("cs") || !identifier(stem) {
        return Err("expected a C# builder file such as Badge.cs".into());
    }
    let text = fs::read_to_string(source).map_err(|e| e.to_string())?;
    let text = text.trim_start_matches('\u{feff}');
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let Some(declaration) = line.trim().strip_prefix("namespace ") else {
            offset += line.len();
            continue;
        };
        let Some(namespace) = declaration
            .strip_suffix(';')
            .map(str::trim)
            .filter(|s| s.split('.').all(identifier))
        else {
            break;
        };
        // Rewrite only the declaration line, never a similar phrase in an earlier comment.
        let isolated = format!("{unit}.{namespace}");
        let (before, rest) = text.split_at(offset);
        let code = format!("{before}namespace {isolated};\n{}", &rest[line.len()..]);
        write(&dir.join(format!("{unit}.cs")), &code)?;
        return Ok(format!("{isolated}.{stem}"));
    }
    Err("expected a file-scoped namespace such as namespace Example.Controls;".into())
}

/// Replace `target` with a recursive copy of `source`.
fn copy_dir(source: &Path, target: &Path) -> Result<(), String> {
    if target.exists() {
        fs::remove_dir_all(target).map_err(|err| format!("{}: {err}", target.display()))?;
    }
    fs::create_dir_all(target).map_err(|err| format!("{}: {err}", target.display()))?;
    for entry in fs::read_dir(source).map_err(|err| format!("{}: {err}", source.display()))? {
        let entry = entry.map_err(|err| err.to_string())?;
        let from = entry.path();
        let to = target.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to).map_err(|err| format!("{}: {err}", from.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use tertium_compiler::{check_project_screen, discover, register_catalogs};

    /// Import two independent controls with identical C# names and wire component names.
    fn fixture(root: &Path) -> Project {
        fs::create_dir(root.join("app")).unwrap();
        fs::write(
            root.join("tertium.json"),
            r#"{"name":"Test","targets":["windows"]}"#,
        )
        .unwrap();
        fs::write(root.join("app/index.t.json"), "").unwrap();
        fs::write(root.join("app/index.t.rs"), "").unwrap();
        let packages = ["a", "b"].map(|label| {
            let dir = root.join(label);
            fs::create_dir(&dir).unwrap();
            let id = format!("https://{label}.test/catalog.json");
            fs::write(dir.join("Chip.cs"), format!(r#"using A2UI.WinUI.Hosting;
using Microsoft.UI.Xaml.Controls;
namespace Example.Controls;
internal static class Chip {{ internal static TextBlock Build(ComponentNode node) => new() {{ Text = "{label}" }}; }}
"#)).unwrap();
            json!({"root":dir,"catalog":{"$id":id,"catalogId":id,"protocolVersion":"1.0",
                "components":{"Badge":{"type":"object","properties":{"component":{"const":"Badge"}}}}},
                "components":{"Badge":{"implementations":{"windows":"Chip.cs"}}}})
        });
        let mut project = discover(root).unwrap();
        register_catalogs(&mut project, &packages).unwrap();
        project
    }

    #[test]
    fn emits_independent_catalogs_alongside_basic() {
        // Basic owns the parent, while each child selects a different custom catalog.
        let dir = tempfile::tempdir().unwrap();
        let project = fixture(dir.path());
        let basic = "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";
        let surface = json!({"version":"1.0","createSurface":{"surfaceId":"test","catalogId":basic,"components":[
            {"id":"root","component":"Column","children":["a","b"]},
            {"id":"a","component":"Badge","@catalogId":project.controls[0].catalog_id},
            {"id":"b","component":"Badge","@catalogId":project.controls[1].catalog_id}
        ]}});
        check_project_screen(
            &project,
            Path::new("app/index.t.json"),
            &surface,
            &json!({"model":{},"actions":{}}),
        )
        .unwrap();
        let host = emit(dir.path(), &project).unwrap();
        let registry = fs::read_to_string(host.join("GeneratedControls.cs")).unwrap();
        assert_eq!(registry.matches("Catalog.FromJson").count(), 2);
        assert!(!registry.contains(basic));
        for (index, package) in project.controls.iter().enumerate() {
            let unit = format!("Control{index}_0");
            let code = fs::read_to_string(host.join(format!("ControlSources/{unit}.cs"))).unwrap();
            assert!(code.contains(&format!("namespace {unit}.Example.Controls;")));
            assert!(registry.contains(&package.catalog_id));
            assert!(registry.contains(&format!(
                r#"[@"Badge"] = global::{unit}.Example.Controls.Chip.Build"#
            )));
        }
        // The fixture manifest declares no packages, so a second emit drops
        // the control sources while keeping the shell.
        let plain = discover(dir.path()).unwrap();
        emit(dir.path(), &plain).unwrap();
        assert!(!host.join("ControlSources").exists());
    }

    #[test]
    fn rejects_incomplete_windows_registrations_and_invalid_sources() {
        // No surface references this component. The complete document still needs its builder.
        let dir = tempfile::tempdir().unwrap();
        let mut project = fixture(dir.path());
        let package = &mut project.controls[0];
        let source = &package.components["Badge"].implementations["windows"];
        fs::write(source, "namespace Example { }").unwrap();
        let error = emit_controls(dir.path(), std::slice::from_ref(package)).unwrap_err();
        assert!(
            error.contains("file-scoped namespace") && error.contains("Chip.cs"),
            "{error}"
        );
        package
            .components
            .get_mut("Badge")
            .unwrap()
            .implementations
            .clear();
        for remove_entry in [false, true] {
            if remove_entry {
                package.components.clear();
            }
            let error = emit_controls(dir.path(), std::slice::from_ref(package)).unwrap_err();
            for expected in [
                &package.catalog_id[..],
                "Badge",
                "Windows implementation path",
            ] {
                assert!(error.contains(expected), "{error}");
            }
        }
    }

    /// The emitted host must carry the shared shell verbatim and point the
    /// project at this app's session DLL and the sibling renderer.
    #[test]
    fn emit_writes_the_shell_and_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("app")).unwrap();
        fs::write(
            root.join("tertium.json"),
            r#"{"name":"Test","targets":["windows"]}"#,
        )
        .unwrap();
        fs::write(root.join("app/index.t.json"), "").unwrap();
        fs::write(root.join("app/index.t.rs"), "").unwrap();
        let project = discover(&root).unwrap();
        let host = emit(&root, &project).unwrap();
        assert_eq!(host, root.join(".tertium/hosts/windows"));
        for file in [
            "App.xaml",
            "App.xaml.cs",
            "MainWindow.xaml",
            "MainWindow.xaml.cs",
            "HostRequests.cs",
            "NativeSession.cs",
            "app.manifest",
            "global.json",
            "GeneratedMedia.cs",
            "TertiumApp.csproj",
        ] {
            assert!(host.join(file).is_file(), "{file}");
        }
        let project = fs::read_to_string(host.join("TertiumApp.csproj")).unwrap();
        assert!(
            project.contains(
                r"$(MSBuildThisFileDirectory)..\..\..\target\x86_64-pc-windows-msvc\release\tertium_app.dll"
            ),
            "{project}"
        );
        assert!(project.contains("A2UI.WinUI.csproj"), "{project}");
        assert!(!project.contains("/* RENDERER */"), "{project}");
        let registry = fs::read_to_string(host.join("GeneratedControls.cs")).unwrap();
        assert!(registry.contains("Catalog[] Load()"));
        assert!(!registry.contains("Catalog.FromJson"));
        // No media block means the fail-closed generated defaults.
        let media = fs::read_to_string(host.join("GeneratedMedia.cs")).unwrap();
        assert!(media.contains("internal static readonly string[] Hosts = [];"), "{media}");
        assert!(media.contains("internal const bool AnyHttps = false;"), "{media}");
        assert!(media.contains("internal const bool RuntimeDisclosure = false;"), "{media}");
        let rsp = fs::read_to_string(host.join("Directory.Build.rsp")).unwrap();
        let renderer = project
            .split("<ProjectReference Include=\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let targets = Path::new(renderer).with_file_name("JsonEverything.targets");
        assert!(targets.is_absolute());
        let rsp = rsp.replace('\\', "/");
        let targets = targets.to_string_lossy().replace('\\', "/");
        assert_eq!(
            rsp.lines().collect::<Vec<_>>(),
            [
                "-p:ShouldUnsetParentConfigurationAndPlatform=false",
                &format!("-p:CustomBeforeMicrosoftCommonCrossTargetingTargets=\"{targets}\""),
                &format!(
                    "-restoreProperty:CustomBeforeMicrosoftCommonCrossTargetingTargets=\"{targets}\""
                ),
            ]
        );
    }

    /// The generated media constants carry the manifest's media policy.
    #[test]
    fn emits_the_manifest_media_policy() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir(root.join("app")).unwrap();
        fs::write(
            root.join("tertium.json"),
            r#"{"name":"Test","targets":["windows"],"media":{"hosts":["api.weather.gov","cdn.example.com"],"runtimeDisclosure":true}}"#,
        )
        .unwrap();
        fs::write(root.join("app/index.t.json"), "").unwrap();
        fs::write(root.join("app/index.t.rs"), "").unwrap();
        let project = discover(&root).unwrap();
        let host = emit(&root, &project).unwrap();
        let media = fs::read_to_string(host.join("GeneratedMedia.cs")).unwrap();
        assert!(media.contains("        \"api.weather.gov\","), "{media}");
        assert!(media.contains("        \"cdn.example.com\","), "{media}");
        assert!(media.contains("internal const bool AnyHttps = false;"), "{media}");
        assert!(media.contains("internal const bool RuntimeDisclosure = true;"), "{media}");
    }
}

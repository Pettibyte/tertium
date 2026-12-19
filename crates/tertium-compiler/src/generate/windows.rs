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
use tertium_compiler::Project;

/// The renderer is consumed in place from the sibling checkout
/// (`specs/windows-target.md`); a missing checkout fails the MSBuild build.
const RENDERER_PROJECT: &str = "openclaw-windows-node/src/OpenClaw.Tray.WinUI/A2UI/A2UI.WinUI.csproj";

/// Build the unpackaged WinUI 3 host for a checked app.
pub(crate) fn build(root: &Path, project: &Project) -> Result<(), String> {
    if !project.pages.iter().any(|page| page.route == "/") {
        return Err("the Windows build needs an index page at /".into());
    }
    if !cfg!(target_os = "windows") {
        return Err("the Windows build needs Windows".into());
    }
    let host = emit(root)?;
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

/// Write the host shell and project file into `.tertium/hosts/windows`.
///
/// The shell is copied verbatim from `hosts/windows/Host`; only the project
/// file is rendered, because the session DLL and renderer locations depend on
/// this checkout and app.
fn emit(root: &Path) -> Result<std::path::PathBuf, String> {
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
    let checkout = checkout.to_string_lossy().trim_start_matches("\\\\?\\").to_string();
    let renderer = Path::new(&checkout)
        .parent()
        .ok_or("the checkout has no parent directory")?
        .join(RENDERER_PROJECT);
    let renderer = renderer
        .to_str()
        .ok_or("the renderer path must be UTF-8")?
        .replace('\\', "/");
    let project_file = include_str!("../../templates/windows/TertiumApp.csproj")
        .replace("/* RENDERER */", &renderer);
    write(&host.join("TertiumApp.csproj"), &project_file)?;
    Ok(host)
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

    /// The emitted host must carry the shared shell verbatim and point the
    /// project at this app's session DLL and the sibling renderer.
    #[test]
    fn emit_writes_the_shell_and_project() {
        let root = std::env::temp_dir().join(format!("ttm-windows-emit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let host = emit(&root).unwrap();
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
        fs::remove_dir_all(&root).unwrap();
    }
}
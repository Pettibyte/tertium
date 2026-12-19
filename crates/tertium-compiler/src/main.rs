//! Runs the local Tertium development workflow.
//!
//! The CLI coordinates discovery, Rust contract extraction, screen checks, and
//! host tools. The library modules own validation rules. The Web host owns rendering.
mod generate;

use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tertium_compiler::{Page, Project, check_project_screen, discover};

fn main() {
    if let Err(error) = run() {
        eprintln!("ttm: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let cwd = env::current_dir().map_err(|err| err.to_string())?;
    match args.as_slice() {
        ["new", name] => generate::starter(&cwd, name),
        ["check"] | ["build", "web" | "ios" | "macos" | "windows"] | ["dev", "web"] => {
            // Every target and the app's Rust tests use the same checked registry.
            let dev = args[0] == "dev";
            let mut project = discover(&cwd)?;
            let contracts = generate::contracts(&cwd, &mut project)?;
            let screens = check(&project, &contracts)?;
            generate::registry(&project, &screens)?;
            let initial = dev.then(|| source_snapshot(&project));
            if args == ["build", "ios"] {
                if !project.targets.iter().any(|target| target == "ios") {
                    return Err("ios is not a selected target".into());
                }
                return generate::build_ios(&cwd, &project);
            }
            if args == ["build", "macos"] {
                if !project.targets.iter().any(|target| target == "macos") {
                    return Err("macos is not a selected target".into());
                }
                return generate::build_macos(&cwd, &project);
            }
            if args == ["build", "windows"] {
                if !project.targets.iter().any(|target| target == "windows") {
                    return Err("windows is not a selected target".into());
                }
                return generate::build_windows(&cwd, &project);
            }
            if args == ["check"] {
                println!("Checked {} screen(s)", screens.len());
                return Ok(());
            }
            if !project.targets.iter().any(|target| target == "web") {
                return Err("web is not a selected target".into());
            }
            if !project.pages.iter().any(|page| page.route == "/") {
                return Err("The Web host needs an index page at /".into());
            }
            let web = generate::web(&cwd, &project, &screens, dev)?;
            if let Some(initial) = initial {
                preview(&cwd, &web, project, contracts, screens, initial)
            } else {
                command(&web, "npm", &["exec", "--", "vite", "build"])?;
                // GitHub Pages serves this entry at the original URL for missing paths.
                let bundle = project.root.join("dist/web");
                fs::copy(bundle.join("index.html"), bundle.join("404.html"))
                    .map_err(|err| format!("Cannot create Web fallback: {err}"))?;
                println!("Web bundle: dist/web/");
                Ok(())
            }
        }
        ["build" | "dev", target] => Err(format!(
            "Target {target:?} is not supported by this development CLI"
        )),
        _ => Err(
            "Usage: ttm new <name> | check | build web | build ios | build macos | build windows | dev web".into(),
        ),
    }
}

// The helper checks the complete set of keys before any route lookup.
fn check(project: &Project, contracts: &generate::Contracts) -> Result<Vec<Value>, String> {
    validate_access(project, contracts)?;
    project
        .pages
        .iter()
        .map(|page| read_screen(project, page, &contracts[&page.route]))
        .collect()
}

fn validate_access(project: &Project, contracts: &generate::Contracts) -> Result<(), String> {
    let mut sign_in: Option<&Page> = None;
    let mut protected: Option<&Page> = None;
    for page in &project.pages {
        let contract = &contracts[&page.route];
        if contract["access"] == "authenticated" {
            protected.get_or_insert(page);
            if contract["accessHook"] != true {
                return Err(format!(
                    "{}: protected route {} needs an access hook",
                    page.controller.display(),
                    page.route
                ));
            }
        }
        if contract["signIn"] == true {
            if let Some(prior) = sign_in.replace(page) {
                return Err(format!(
                    "{}: duplicate sign-in marker (also in {})",
                    page.controller.display(),
                    prior.controller.display()
                ));
            }
            if contract["access"] != "public" || !page.params.is_empty() {
                return Err(format!(
                    "{}: sign-in route {} must be public and have no parameters",
                    page.controller.display(),
                    page.route
                ));
            }
        }
    }
    if let (Some(page), None) = (protected, sign_in) {
        return Err(format!(
            "{}: protected route {} needs a public sign-in page",
            page.controller.display(),
            page.route
        ));
    }
    Ok(())
}

fn read_screen(project: &Project, page: &Page, contract: &Value) -> Result<Value, String> {
    let value = serde_json::from_slice(
        &fs::read(&page.screen).map_err(|e| format!("{}: {e}", page.screen.display()))?,
    )
    .map_err(|e| format!("{}: {e}", page.screen.display()))?;
    check_project_screen(project, &page.screen, &value, contract)
        .map_err(|error| format!("route {}: {error}", page.route))?;
    Ok(value)
}

// The browser gets only checked screen files. The source watcher never passes
// unchecked app edits directly to Vite.
fn preview(
    root: &Path,
    web: &Path,
    mut project: Project,
    mut contracts: generate::Contracts,
    mut compiled: Vec<Value>,
    mut last: SourceSnapshot,
) -> Result<(), String> {
    let mut child = Command::new("npm")
        .args(["exec", "--", "vite"])
        .current_dir(web)
        .stdin(Stdio::null())
        .spawn()
        .map_err(|e| format!("npm: {e}"))?;
    let manifest = root.join("tertium.json");
    let initial_manifest = last.get(&manifest).cloned();
    let catalog_paths: Vec<_> = project
        .controls
        .iter()
        .map(|package| package.catalog_path.clone())
        .collect();
    let initial_catalogs: Vec<_> = catalog_paths
        .iter()
        .map(|path| last.get(path).cloned())
        .collect();
    let mut published = generate::preview_screens(&project, &compiled);
    let mut needs_rebuild = false;
    let result = (|| loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return if status.success() {
                Ok(())
            } else {
                Err(format!("Vite exited with {status}"))
            };
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
        let next = source_snapshot(&project);
        if next == last {
            continue;
        }
        let is_rust_input = |path: &&PathBuf| {
            **path != manifest
                && !catalog_paths.contains(path)
                && !path.to_str().is_some_and(|name| name.ends_with(".t.json"))
        };
        needs_rebuild |= next
            .iter()
            .filter(|(path, _)| is_rust_input(path))
            .ne(last.iter().filter(|(path, _)| is_rust_input(path)));
        last = next;
        let refresh = (|| {
            if last.get(&manifest) != initial_manifest.as_ref() {
                return Err("tertium.json changed. Restart preview".into());
            }
            if catalog_paths
                .iter()
                .map(|path| last.get(path))
                .ne(initial_catalogs.iter().map(Option::as_ref))
            {
                return Err("Control catalog changed. Restart preview".into());
            }
            let mut candidate = discover(root)?;
            if candidate
                .pages
                .iter()
                .map(page_key)
                .ne(project.pages.iter().map(page_key))
            {
                return Err("The route table changed. Restart preview".into());
            }
            let screens = if needs_rebuild {
                // Leave this flag set after an error so the next edit retries the rebuild.
                let metadata = generate::contracts(root, &mut candidate)?;
                if generate::web_packages(&candidate)? != generate::web_packages(&project)?
                    || source_snapshot(&candidate) != last
                {
                    return Err(
                        "Control packages or sources changed during compilation. Restart preview"
                            .into(),
                    );
                }
                let screens = check(&candidate, &metadata)?;
                generate::registry(&candidate, &screens)?;
                generate::wasm(root, web)?;
                compiled = screens.clone();
                // Subsequent screen-only edits must use the new Rust binding descriptors.
                project = candidate;
                contracts = metadata;
                needs_rebuild = false;
                screens
            } else {
                let screens = check(&project, &contracts)?;
                for ((bundle, screen), page) in compiled.iter().zip(&screens).zip(&project.pages) {
                    if generate::wire_signature(&project, page, bundle)?
                        != generate::wire_signature(&project, page, screen)?
                    {
                        // Only changed wiring requires a new Rust artifact.
                        generate::registry(&project, &screens)?;
                        generate::wasm(root, web)?;
                        compiled = screens.clone();
                        break;
                    }
                }
                screens
            };
            published = generate::preview_screens(&project, &screens);
            generate::preview_files(web, &published, "")
        })();
        if let Err(error) = refresh {
            eprintln!("{error}");
            generate::preview_files(web, &published, &error)?;
        }
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn page_key(page: &Page) -> (&str, &Path, &Path) {
    (&page.route, &page.screen, &page.controller)
}

type SourceSnapshot = std::collections::BTreeMap<PathBuf, Vec<u8>>;

// Watch app inputs only. Generated files would trigger another refresh on each write.
fn source_snapshot(project: &Project) -> SourceSnapshot {
    let root = &project.root;
    fn collect(path: &Path, files: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>) {
        let Ok(list) = fs::read_dir(path) else {
            return;
        };
        for entry in list.flatten() {
            let path = entry.path();
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => collect(&path, files),
                Ok(kind) if kind.is_file() => {
                    if let Ok(bytes) = fs::read(&path) {
                        files.insert(path, bytes);
                    }
                }
                _ => (),
            }
        }
    }
    let mut files = Default::default();
    collect(&root.join("app"), &mut files);
    collect(&root.join("src"), &mut files);
    let app_files = [root.join("Cargo.toml"), root.join("tertium.json")];
    let catalog_files = project
        .controls
        .iter()
        .map(|package| package.catalog_path.clone());
    for path in app_files.into_iter().chain(catalog_files) {
        if let Ok(bytes) = fs::read(&path) {
            files.insert(path, bytes);
        }
    }
    files
}

fn command(cwd: &Path, name: &str, args: &[&str]) -> Result<(), String> {
    let status = Command::new(name)
        .args(args)
        .current_dir(cwd)
        .status()
        .map_err(|e| format!("{name}: {e}"))?;
    if !status.success() {
        return Err(format!("{name} exited with {status}"));
    }
    Ok(())
}

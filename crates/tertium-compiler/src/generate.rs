//! Copies app templates and generates the Rust and platform entry points.
//!
//! The compiler checks screens before they enter a platform registry.
mod ios;
mod macos;
mod release;
mod windows;
use super::command;
pub(super) use ios::build as build_ios;
pub(super) use macos::build as build_macos;
pub(super) use windows::build as build_windows;
use minijinja::{Environment, context};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tertium_compiler::{Page, Project, action_sources, renderer_support};

// The installed development CLI still needs the checkout it was built from.
const CHECKOUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

/// Create a Web starter without replacing an existing app.
pub(super) fn starter(parent: &Path, name: &str) -> Result<(), String> {
    if !name.bytes().next().is_some_and(|b| b.is_ascii_alphabetic())
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(
            "App name must start with an ASCII letter and use letters, numbers, - or _".into(),
        );
    }
    let checkout = fs::canonicalize(CHECKOUT).map_err(|e| e.to_string())?;
    let root = parent.join(name);
    fs::create_dir(&root).map_err(|e| format!("{}: {e}", root.display()))?;
    render(
        &root.join("Cargo.toml"),
        include_str!("../templates/starter/Cargo.toml.j2"),
        context! {
            api => js_literal(&checkout.join("crates/tertium"))?,
            controls => js_literal(&checkout.join("crates/tertium-controls"))?,
            web_bridge => js_literal(&checkout.join("hosts/web/bridge"))?,
            native_bridge => js_literal(&checkout.join("hosts/bridge"))?,
            windows_bridge => js_literal(&checkout.join("hosts/windows/bridge"))?,
        },
    )?;
    for (path, source) in [
        (
            ".gitignore",
            include_str!("../templates/starter/.gitignore"),
        ),
        (
            "src/lib.rs",
            include_str!("../templates/starter/src/lib.rs"),
        ),
        (
            "app/index.t.rs",
            include_str!("../templates/starter/app/index.t.rs"),
        ),
        (
            "app/index.t.json",
            include_str!("../templates/starter/app/index.t.json"),
        ),
    ] {
        write(&root.join(path), source)?;
    }
    write(
        &root.join("tertium.json"),
        &(json!({"name":name,"targets":["web"]}).to_string() + "\n"),
    )?;
    println!("Created {name}/");
    Ok(())
}

/// Type descriptors keyed by URL pattern, never by traversal order.
pub(super) type Contracts = BTreeMap<String, Value>;

// Reject duplicate keys before the JSON decoder can overwrite a contract.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    #[serde(deserialize_with = "unique_pages")]
    pages: Contracts,
    catalogs: Vec<Value>,
}

fn unique_pages<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Contracts, D::Error> {
    // The helper is private, but bad generated wiring must not silently pass.
    struct Pages;
    impl<'de> serde::de::Visitor<'de> for Pages {
        type Value = Contracts;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a map keyed by unique route patterns")
        }
        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Contracts, M::Error> {
            let mut pages = Contracts::new();
            while let Some((pattern, contract)) = map.next_entry::<String, Value>()? {
                if pages.insert(pattern.clone(), contract).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate route {pattern}"
                    )));
                }
            }
            Ok(pages)
        }
    }
    d.deserialize_map(Pages)
}

/// Run the Rust type helper without compiling a target or creating a session.
pub(super) fn contracts(root: &Path, project: &mut Project) -> Result<Contracts, String> {
    let generated = root.join(".tertium");
    app_rust(&generated, project)?;
    // On a macOS host the registry include is live (target_os = "macos"), but
    // the real registry needs the checked screens and is only published after
    // this helper returns. A placeholder keeps the contract build compiling;
    // the registry step replaces it before any host or device build.
    write(
        &generated.join("registry.rs"),
        "// Placeholder replaced by `ttm check` once the screens are checked.\n#[allow(dead_code)]\nfn __tertium_open_compiled_session(\n    _wake: std::sync::Arc<dyn Fn() + Send + Sync>,\n) -> Result<tertium::TertiumAppSession, tertium::SessionError> {\n    unreachable!(\"ttm check publishes the real registry before any build\")\n}\n",
    )?;
    let route_records: Vec<_> = project.pages.iter().map(|page| {
        json!({
            "pattern": page.route,
            "params": page.params,
            "destination": page.destination,
            "arguments": page.arguments.iter().map(|arg| json!({"field":arg.field,"type":arg.ty})).collect::<Vec<_>>(),
        })
    }).collect();
    write(
        &generated.join("routes.json"),
        &serde_json::to_string_pretty(&route_records).map_err(|e| e.to_string())?,
    )?;
    // Reserve stdout for the contract JSON consumed by the CLI.
    write(
        &generated.join("contract.rs"),
        &quote! {
            fn main() { println!("{}", tertium_app::__tertium_contracts()); }
        }
        .to_string(),
    )?;
    release::check(project)?;
    let output = Command::new("cargo")
        .args(["run", "--quiet", "--bin", "tertium-contract"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let metadata: Metadata =
        serde_json::from_slice(&output.stdout).map_err(|e| format!("Invalid app contract: {e}"))?;
    for page in &project.pages {
        if !metadata.pages.contains_key(&page.route) {
            return Err(format!(
                "{}: missing contract for {}",
                page.controller.display(),
                page.route
            ));
        }
    }
    if metadata.pages.len() != project.pages.len() {
        return Err("Unexpected route in app contracts".into());
    }
    tertium_compiler::register_catalogs(project, &metadata.catalogs)?;
    Ok(metadata.pages)
}

// Screen bytes never enter the modules compiled by the metadata helper.
fn app_rust(generated: &Path, project: &Project) -> Result<(), String> {
    let modules = project
        .pages
        .iter()
        .enumerate()
        .map(|(index, page)| {
            let module = format_ident!("page_{index}");
            let controller = page
                .controller
                .to_str()
                .ok_or("The controller path must be UTF-8")?;
            Ok((
                module.clone(),
                quote! { #[path = #controller] mod #module; },
            ))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let (module_names, modules): (Vec<_>, Vec<_>) = modules.into_iter().unzip();
    let destinations = project.pages.iter().map(destination);
    let patterns = project.pages.iter().map(|page| &page.route);
    let keys = project.pages.iter().map(|page| &page.route);
    // Type-check opt-in hooks in the native helper without constructing any app state.
    let initialize = project.initialize.then(|| quote! {
        fn check_initialize(ctx: tertium::StartupContext<crate::App>) -> impl std::future::Future<Output = ()> {
            crate::initialize(ctx)
        }
        let _ = check_initialize;
    });
    let startup = project.startup.then(|| quote! {
        fn check_startup(ctx: tertium::StartupContext<crate::App>) -> impl std::future::Future<Output = Option<tertium::Route>> {
            crate::startup(ctx)
        }
        let _ = check_startup;
    });
    let lifecycle = project.lifecycle.then(|| {
        quote! {
            let _: fn(&mut crate::App, tertium::Lifecycle) = crate::lifecycle;
        }
    });
    write(
        &generated.join("pages.rs"),
        &quote! {
            #(#modules)*
            #[doc(hidden)]
            pub fn __tertium_contracts() -> serde_json::Value {
                let _ = crate::App::default;
                #initialize
                #startup
                #lifecycle
                // Referencing factories keeps controller code checked in metadata-only builds.
                #(let _ = (#module_names::__tertium_configure_route, #module_names::__tertium_access);)*
                let mut packages = vec![tertium_controls::catalog()];
                packages.extend(crate::catalogs());
                serde_json::json!({"pages": {#(#keys: #module_names::__tertium_contract()),*}, "catalogs":packages})
            }
            /// Typed destinations generated from the app's URL patterns.
            pub mod routes {
                /// Match a local URL path against the app's route patterns.
                pub static TABLE: tertium::RouteTable = tertium::RouteTable::new(&[#(#patterns),*]);
                #(#destinations)*
            }
            #[cfg(any(
                test,
                target_arch = "wasm32",
                target_os = "ios",
                target_os = "macos",
                target_os = "windows"
            ))]
            include!(concat!(env!("CARGO_MANIFEST_DIR"), "/.tertium/registry.rs"));
        }
        .to_string(),
    )
}

fn destination(page: &Page) -> TokenStream {
    let name = format_ident!("{}", page.destination);
    let pattern = &page.route;
    let fields: Vec<_> = page
        .arguments
        .iter()
        .map(|arg| format_ident!("r#{}", arg.field))
        .collect();
    let types: Vec<_> = page
        .arguments
        .iter()
        .map(|arg| format_ident!("{}", arg.ty))
        .collect();
    let count = fields.len();
    let indices = 0..count;
    let decl = if fields.is_empty() {
        quote! { ; }
    } else {
        quote! { { #(pub #fields: #types),* } }
    };
    let decoded = if fields.is_empty() {
        quote! { Self }
    } else {
        quote! { Self { #(#fields: #types::try_from(route.segments()[#indices].as_str())?),* } }
    };
    quote! {
        #(
            /// One decoded segment of a destination path.
            #[derive(Clone, Debug, Eq, PartialEq, Hash)]
            pub struct #types(String);

            impl #types {
                /// Read the decoded segment without allocating.
                pub fn as_str(&self) -> &str { &self.0 }
            }
            impl TryFrom<String> for #types {
                type Error = tertium::SessionError;
                fn try_from(value: String) -> Result<Self, Self::Error> {
                    tertium::Route::valid_segment(&value).then_some(Self(value))
                        .ok_or(tertium::SessionError::InvalidRoute)
                }
            }
            impl TryFrom<&str> for #types {
                type Error = tertium::SessionError;
                fn try_from(value: &str) -> Result<Self, Self::Error> { Self::try_from(value.to_owned()) }
            }
            impl ::core::fmt::Display for #types {
                fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                    f.write_str(self.as_str())
                }
            }
        )*
        #[doc = concat!("Destination for `", #pattern, "`.")]
        #[derive(Clone, Debug, Eq, PartialEq)]
        pub struct #name #decl
        impl From<#name> for tertium::Route {
            fn from(_destination: #name) -> Self {
                tertium::Route::new(#pattern, [#(_destination.#fields.0),*])
            }
        }
        impl TryFrom<&tertium::Route> for #name {
            type Error = tertium::SessionError;
            fn try_from(route: &tertium::Route) -> Result<Self, Self::Error> {
                if route.pattern() != #pattern || route.segments().len() != #count {
                    return Err(tertium::SessionError::InvalidRoute);
                }
                Ok(#decoded)
            }
        }
    }
}

// Both hosts open the same checked route factories and app session.
pub(super) fn registry(project: &Project, screens: &[Value]) -> Result<(), String> {
    let modules = (0..project.pages.len()).map(|index| format_ident!("page_{index}"));
    let specs = project.pages.iter().zip(modules).zip(screens).map(|((page, module), screen)| {
        let pattern = &page.route;
        let surface_json = screen.to_string();
        let surface_id = surface_id(screen);
        let sources = action_sources(project, &page.screen, screen)?
            .into_iter().map(|(action, source)| quote! { (#action, #source) });
        Ok(quote! {
            tertium::RouteSpec {
                pattern: #pattern,
                sign_in: #module::__TERTIUM_SIGN_IN,
                access: Box::new({
                    let app = app.clone();
                    move |route| #module::__tertium_access(route, &app)
                }),
                surface_id: #surface_id,
                surface_json: #surface_json,
                configure: Box::new({
                    let app = app.clone();
                    move |session, route| #module::__tertium_configure_route(session, &[#(#sources),*], route, &app)
                }),
            }
        })
    }).collect::<Result<Vec<_>, String>>()?;
    // Capture the same app instance as the route factories before lifecycle takes ownership.
    let initialize = project.initialize.then(|| {
        quote! {
            let initialize_app = app.clone();
        }
    });
    let install = project.initialize.then(|| {
        quote! {
            let session = session.with_initializer(move |ctx| {
                crate::initialize(tertium::StartupContext::__from_page(ctx, &initialize_app))
            });
        }
    });
    let saved = if project.startup {
        quote! { Some(Box::new({
            let app = app.clone();
            move |ctx| Box::pin(crate::startup(tertium::StartupContext::__from_page(ctx, &app)))
        })) }
    } else {
        quote! { None }
    };
    let lifecycle = if project.lifecycle {
        quote! { Some(Box::new(move |event| app.lifecycle(event, crate::lifecycle))) }
    } else {
        quote! { None }
    };
    // Both Apple hosts export the same matched-build C ABI (`tertium_ios_*`).
    let native_open = (project.targets.iter().any(|target| target == "ios")
        || project.targets.iter().any(|target| target == "macos"))
        .then(|| quote! {
            #[cfg(any(target_os = "ios", target_os = "macos"))]
            /// # Safety
            /// `session_id` must be writable. Wake must remain callable after close.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn tertium_ios_open(registration: u64, wake: Option<extern "C" fn(u64)>, session_id: *mut u32) -> *mut tertium::TertiumAppSession {
                unsafe { tertium_bridge::into_handle(__tertium_open_compiled_session, registration, wake, session_id) }
            }
        });
    // The Windows host exports the same matched-build C ABI (`tertium_windows_*`),
    // opened through the Phase 2 bridge's threaded session loop.
    let windows_open = project
        .targets
        .iter()
        .any(|target| target == "windows")
        .then(|| quote! {
            #[cfg(target_os = "windows")]
            /// # Safety
            /// `session_id` must be writable. Wake must remain callable after close.
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn tertium_windows_open(registration: u64, wake: Option<extern "C" fn(u64)>, session_id: *mut u32) -> *mut tertium::TertiumAppSession {
                // open_with documents the same caller contract; the factory is this app's
                // generated compiled-session opener.
                tertium_windows_bridge::open_with(__tertium_open_compiled_session, registration, wake, session_id)
            }
        });
    let registry = quote! {
        fn __tertium_open_compiled_session(wake: std::sync::Arc<dyn Fn()+Send+Sync>) -> Result<tertium::TertiumAppSession, tertium::SessionError> {
            let app = tertium::__private::AppState::new(crate::App::default());
            let routes = vec![#(#specs),*];
            #initialize
            let session = tertium::TertiumAppSession::open_routed(routes, #saved, #lifecycle, wake)?;
            #install
            Ok(session)
        }
        #[cfg(target_arch = "wasm32")]
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub fn open_web_app_session(wake: wasm_bindgen::JsValue) -> Result<tertium_web_bridge::WebAppSession, String> {
            tertium_web_bridge::open(wake, __tertium_open_compiled_session)
        }
        #native_open
        #windows_open
    };
    write(
        &project.root.join(".tertium/registry.rs"),
        &registry.to_string(),
    )
}

/// Identify the compiled wiring a screen edit must preserve.
pub(super) fn wire_signature<'a>(
    project: &Project,
    page: &Page,
    surface: &'a Value,
) -> Result<(&'a str, BTreeMap<String, String>), String> {
    Ok((
        surface_id(surface),
        action_sources(project, &page.screen, surface)?,
    ))
}

fn surface_id(surface: &Value) -> &str {
    surface["createSurface"]["surfaceId"]
        .as_str()
        .unwrap_or_default()
}

/// Renders a canonicalized path for a Vite `/@fs/` URL. Windows' `canonicalize`
/// prepends the `\\?\` verbatim prefix, which Vite cannot resolve, so strip it;
/// non-Windows paths have no prefix and pass through unchanged.
fn vite_fs_path(path: &Path) -> String {
    let text = path.display().to_string();
    text.strip_prefix(r"\\?\").unwrap_or(&text).to_string()
}

// The generated Vite root is .tertium/hosts/web. Use the original modules so
// relative imports within an app control do not require a second package layout.
pub(super) fn web_packages(project: &Project) -> Result<Vec<Value>, String> {
    let mut packages = Vec::new();
    let mut index = 0;
    for package in &project.controls {
        let mut components = Vec::new();
        for (name, control) in &package.components {
            let Some(path) = control.implementations.get("web") else {
                continue;
            };
            // Packages can live outside the app. Use Vite's explicit filesystem URL.
            let module = match path.strip_prefix(&project.root) {
                Ok(relative) => Path::new("../../..").join(relative),
                Err(_) => PathBuf::from(format!("/@fs/{}", vite_fs_path(path))),
            };
            components.push(json!({
                "name": js_literal(name)?,
                "module": js_literal(&module.to_string_lossy().replace('\\', "/"))?,
                "symbol": format!("control_{index}"),
            }));
            index += 1;
        }
        if !components.is_empty() {
            packages.push(json!({"id":js_literal(&package.catalog_id)?, "components":components}));
        }
    }
    Ok(packages)
}

/// Generate a Vite project and prepare WASM and npm dependencies.
pub(super) fn web(
    root: &Path,
    project: &Project,
    screens: &[Value],
    dev: bool,
) -> Result<PathBuf, String> {
    let generated = root.join(".tertium");
    let web = generated.join("hosts/web");
    let checkout = Path::new(CHECKOUT);
    // Copy only the host. Vite resolves each renderer from its package.
    for path in [
        "hosts/web/package.json",
        "hosts/web/package-lock.json",
        "hosts/web/src/react/host.tsx",
        "hosts/web/src/react/catalogs.ts",
        "hosts/web/src/react/shell.ts",
        "hosts/web/src/react/theme.ts",
        "hosts/web/src/react/tertium.css",
        "hosts/web/src/requests.ts",
    ] {
        let source = checkout.join(path);
        write(
            &generated.join(path),
            &fs::read_to_string(&source).map_err(|e| format!("{}: {e}", source.display()))?,
        )?;
    }
    write(
        &web.join("index.html"),
        include_str!("../templates/web/index.html"),
    )?;
    web_entries(&web, project, dev)?;
    if dev {
        preview_files(&web, &preview_screens(project, screens), "")?;
    }
    wasm(root, &web)?;
    command(&web, "npm", &["ci", "--no-audit", "--no-fund"])?;
    Ok(web)
}

fn web_entries(web: &Path, project: &Project, dev: bool) -> Result<(), String> {
    let generated_catalogs = project.root.join(".tertium/catalogs");
    let mut allow = BTreeSet::from([web, generated_catalogs.as_path()]);
    for control in project
        .controls
        .iter()
        .flat_map(|package| package.components.values())
    {
        if let Some(parent) = control
            .implementations
            .get("web")
            .and_then(|path| path.parent())
        {
            allow.insert(parent);
        }
    }
    render(
        &web.join("vite.config.mjs"),
        include_str!("../templates/web/vite.config.mjs.j2"),
        context! { out => js_literal(&project.root.join("dist/web"))?, allow => js_literal(&allow)? },
    )?;
    // CSS only receives the colors and scale validated by project discovery.
    let theme = serde_json::to_value(&project.theme).map_err(|e| e.to_string())?;
    render(
        &web.join("theme.css"),
        include_str!("../templates/web/theme.css.j2"),
        context! { theme => &theme },
    )?;
    // The app name scopes storage keys on a shared origin.
    let support = &renderer_support()["web"].component_names()?;
    let theme_options: BTreeMap<_, _> = ["mode", "density"]
        .into_iter()
        .filter_map(|key| theme[key].as_str().map(|value| (key, value)))
        .collect();
    render(
        &web.join("app.ts"),
        include_str!("../templates/web/app.ts.j2"),
        context! {
            dev, namespace => js_literal(&project.name)?, drawer => js_literal(&project.drawer)?,
            packages => web_packages(project)?, support => js_literal(support)?,
            theme => js_literal(&theme_options)?,
        },
    )
}

/// Compile bundled screens and their routed registry into the Web project's `pkg/`.
pub(super) fn wasm(root: &Path, web: &Path) -> Result<(), String> {
    let out = web.join("pkg");
    let out = out.to_str().ok_or("The build path must be UTF-8")?;
    command(
        root,
        "wasm-pack",
        &[
            "build",
            "--target",
            "web",
            "--no-pack",
            "--no-opt",
            "--out-dir",
            out,
            "--out-name",
            "app",
        ],
    )
}

/// Pair each checked screen JSON with the pattern used to open that page.
pub(super) fn preview_screens(project: &Project, screens: &[Value]) -> BTreeMap<String, String> {
    project
        .pages
        .iter()
        .zip(screens)
        .map(|(page, screen)| (page.route.clone(), screen.to_string()))
        .collect()
}

/// Publish the checked screen set and diagnostic together, in a single Vite update.
pub(super) fn preview_files(
    web: &Path,
    screens: &BTreeMap<String, String>,
    message: &str,
) -> Result<(), String> {
    write(
        &web.join("preview.json"),
        &json!({"screens":screens,"message":message}).to_string(),
    )
}

fn js_literal(value: &impl serde::Serialize) -> Result<String, String> {
    serde_json::to_string(value).map_err(|e| e.to_string())
}

fn render(path: &Path, source: &str, context: minijinja::Value) -> Result<(), String> {
    let mut env = Environment::new();
    env.set_keep_trailing_newline(true);
    let output = env
        .template_from_str(source)
        .and_then(|template| template.render(context))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    write(path, &output)
}

fn write(path: &Path, content: &str) -> Result<(), String> {
    if fs::read_to_string(path).is_ok_and(|existing| existing == content) {
        return Ok(());
    }
    let parent = path.parent().ok_or("Missing output directory")?;
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    // Do not expose a partial write to Vite's watcher.
    let tmp = path.with_extension(format!("tertium-{}.tmp", std::process::id()));
    fs::write(&tmp, content)
        .and_then(|()| fs::rename(&tmp, path))
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tertium_compiler::{ControlComponent, ControlPackage, discover};

    #[test]
    fn contracts_use_unique_patterns_not_discovery_order() {
        // Duplicate keys must not collapse into a single valid route.
        assert!(
            serde_json::from_str::<Metadata>(r#"{"pages":{"/":{},"/":{}},"catalogs":[]}"#).is_err()
        );
        let data: Metadata =
            serde_json::from_str(r#"{"pages":{"/z":{"id":1},"/a":{"id":2}},"catalogs":[]}"#)
                .unwrap();
        assert_eq!(data.pages["/z"]["id"], 1);
    }

    #[test]
    fn web_entry_uses_local_modules_and_checked_theme_values() -> Result<(), String> {
        struct Scratch(PathBuf);
        impl Drop for Scratch {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let root =
            Scratch(std::env::temp_dir().join(format!("ttm-web-entry-{}", std::process::id())));
        write(&root.0.join("app/index.t.json"), "{}")?;
        write(&root.0.join("app/index.t.rs"), "")?;
        write(
            &root.0.join("tertium.json"),
            r##"{
          "name":"external app", "targets":["web"], "theme":{
            "mode":"dark", "density":"compact", "textScale":1.25,
            "dark":{"primary":"#EEEEEE","onPrimary":"#222222"}
          }
        }"##,
        )?;
        let mut project = discover(&root.0)?;
        project.controls.push(ControlPackage {
            catalog_id: "https://example.test/catalog.json".into(),
            catalog_path: root.0.join("controls/catalog.json"),
            components: BTreeMap::from([(
                "Badge".into(),
                ControlComponent {
                    implementations: BTreeMap::from([(
                        "web".into(),
                        project.root.join("controls/space here.tsx"),
                    )]),
                    bindings: BTreeMap::new(),
                    events: BTreeMap::new(),
                },
            )]),
        });
        let web = project.root.join(".tertium/hosts/web");
        web_entries(&web, &project, false)?;
        let app = fs::read_to_string(web.join("app.ts")).unwrap();
        assert!(app.contains(r#"import control_0 from "../../../controls/space here.tsx";"#));
        assert!(app.contains(r#"["Badge", control_0]"#));
        assert!(app.contains(r#"{"density":"compact","mode":"dark"}"#));
        let theme = fs::read_to_string(web.join("theme.css")).unwrap();
        assert!(theme.contains("--tertium-text-scale: 1.25"));
        assert!(theme.contains("--a2ui-color-primary: #EEEEEE"));
        assert!(theme.contains("--a2ui-color-on-primary: #222222"));
        let packages: Value =
            serde_json::from_str(include_str!("../../../hosts/web/package.json")).unwrap();
        assert_eq!(
            renderer_support()["web"].version.as_deref(),
            packages["dependencies"]["@a2ui/react"].as_str()
        );
        Ok(())
    }
}

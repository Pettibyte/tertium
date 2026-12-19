//! Register explicit Rust catalog exports. Renderer code is never loaded here.

use crate::{Project, schema, screen::descriptor};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

/// Generated catalog and explicit implementation mappings for one Rust package.
#[derive(Debug)]
pub struct ControlPackage {
    /// A2UI catalog ID, independent of the generated file location.
    pub catalog_id: String,
    /// Absolute path to the generated wire catalog, without private descriptors.
    pub catalog_path: PathBuf,
    /// Registrations keyed by name within this catalog.
    pub components: BTreeMap<String, ControlComponent>,
}

/// One component's renderer entries and private Rust type descriptors.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlComponent {
    /// Absolute entry-point paths keyed by target after registration.
    pub implementations: BTreeMap<String, PathBuf>,
    /// Target types for properties whose schemas only specify binding syntax.
    #[serde(default)]
    pub bindings: BTreeMap<String, Value>,
    /// Payload types keyed by the property that declares named actions.
    #[serde(default)]
    pub events: BTreeMap<String, Value>,
}

/// A host advertises complete versioned catalogs, not individual component names.
#[derive(Debug, Deserialize, Serialize)]
pub struct RendererSupport {
    /// Whether the renderer has a checked integration in this milestone.
    pub verified: bool,
    /// Renderer package or host name.
    pub renderer: String,
    /// Pinned package version, if available for this renderer.
    pub version: Option<String>,
    /// Built-in catalog identifiers supported by this host.
    pub catalogs: BTreeSet<String>,
    /// Whether the renderer's sources live outside this checkout and are consumed
    /// by project reference instead of copied. Implementation pointers for such
    /// a target are recorded for extraction but are not required to resolve on
    /// every machine, so a missing sibling checkout cannot break unrelated
    /// targets. See the "consume the renderer in place" decision in
    /// specs/windows-target.md.
    #[serde(default)]
    pub in_place: bool,
}

impl RendererSupport {
    /// Derive runtime registration checks directly from the pinned catalog documents.
    pub fn component_names(&self) -> Result<BTreeMap<String, Vec<String>>, String> {
        let registry = basic_registry()?;
        self.catalogs
            .iter()
            .map(|id| {
                let catalog = registry
                    .get(id)
                    .ok_or_else(|| format!("unknown built-in catalog {id}"))?;
                let components = catalog.schema["components"]
                    .as_object()
                    .ok_or("invalid catalog components")?;
                Ok((id.clone(), components.keys().cloned().collect()))
            })
            .collect()
    }
}

/// Return the checked catalog identities and verification status by target.
pub fn renderer_support() -> &'static BTreeMap<String, RendererSupport> {
    // The host support gate is independent of the imported schemas.
    static SUPPORT: OnceLock<BTreeMap<String, RendererSupport>> = OnceLock::new();
    SUPPORT.get_or_init(|| {
        serde_json::from_str(include_str!("../support/renderers.json"))
            .expect("checked renderer support manifest")
    })
}

/// The registry indexes the wire schema and private package entries by the same ID.
#[derive(Debug)]
pub(super) struct Catalog {
    pub schema: Value,
    /// Index in `Project.controls`. Basic uses the host support table instead.
    pub package: Option<usize>,
}

/// Start the registry with the pinned Basic catalog and no custom controls.
pub(super) fn basic_registry() -> Result<BTreeMap<String, Catalog>, String> {
    let basic = include_str!("../a2ui/catalogs/basic/v1/catalog.json");
    let schema = serde_json::from_str(basic).map_err(|e| e.to_string())?;
    Ok(BTreeMap::from([(
        schema::BASIC_URI.into(),
        Catalog {
            schema,
            package: None,
        },
    )]))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    root: PathBuf,
    catalog: Value,
    components: BTreeMap<String, ControlComponent>,
}

/// Replace the project's imports with the complete list from the trusted Rust helper.
/// Call after discovery and before checking screens or generating renderer registries.
pub fn register_catalogs(project: &mut Project, packages: &[Value]) -> Result<(), String> {
    let mut controls = Vec::new();
    let mut catalogs = basic_registry()?;
    for (index, package) in packages.iter().enumerate() {
        let Export {
            root,
            catalog,
            mut components,
        } = serde_json::from_value(package.clone())
            .map_err(|e| format!("control package {index}: {e}"))?;
        if !root.is_absolute() || !root.is_dir() {
            return Err(format!(
                "control package {index}: expected an absolute package directory, got {}",
                root.display()
            ));
        }
        let (id, catalog) =
            schema::validate_catalog(catalog).map_err(|e| format!("{}: {e}", root.display()))?;
        if catalogs.contains_key(&id) {
            return Err(format!("duplicate catalog registration {id:?}"));
        }
        for (name, component) in &mut components {
            if catalog["components"].get(name).is_none() {
                return Err(format!("unknown registration {name:?} in catalog {id:?}"));
            }
            resolve_component(&root, component)
                .map_err(|e| format!("catalog {id:?}, component {name:?}: {e}"))?;
        }
        catalogs.insert(
            id.clone(),
            Catalog {
                schema: catalog,
                package: Some(index),
            },
        );
        controls.push(ControlPackage {
            catalog_id: id,
            catalog_path: project
                .root
                .join(".tertium/catalogs")
                .join(index.to_string())
                .join("catalog.json"),
            components,
        });
    }
    // Compile all references before publishing anything. Rebase only the validator copy.
    let schemas = if controls.is_empty() {
        None
    } else {
        Some(schema::Schemas::build(catalogs)?)
    };
    for (control, package) in controls.iter().zip(packages) {
        write_catalog(&project.root, &control.catalog_path, &package["catalog"])?;
    }
    project.controls = controls;
    project.schemas = schemas;
    Ok(())
}

fn resolve_component(root: &Path, component: &mut ControlComponent) -> Result<(), String> {
    // A trusted workspace package can share renderer sources with sibling crates.
    for (target, path) in &mut component.implementations {
        if !renderer_support().contains_key(target) {
            return Err(format!("unknown target {target:?}"));
        }
        if path.is_absolute() {
            return Err(format!("target {target}: expected a package-relative path"));
        }
        let source = root.join(&*path);
        if renderer_support()[target].in_place {
            // An in-place renderer is consumed from a sibling checkout by project
            // reference, so its sources are not a build input for this workspace.
            // Record the package-joined pointer without requiring the file here;
            // a missing checkout fails at the project reference, not at check.
            *path = source;
            continue;
        }
        if !source.is_file() {
            return Err(format!(
                "target {target}: missing renderer file {}",
                source.display()
            ));
        }
        *path = fs::canonicalize(&source).map_err(|e| format!("{}: {e}", source.display()))?;
    }
    for (property, ty) in component.bindings.iter().chain(&component.events) {
        if component.events.contains_key(property) && component.bindings.contains_key(property) {
            return Err(format!(
                "property {property:?}: ambiguous binding and event descriptors"
            ));
        }
        if property.is_empty()
            || property.starts_with('@')
            || matches!(property.as_str(), "component" | "id")
        {
            return Err(format!("invalid descriptor property {property:?}"));
        }
        descriptor(ty).map_err(|e| format!("property {property:?}: {e}"))?;
    }
    Ok(())
}

fn write_catalog(root: &Path, path: &Path, catalog: &Value) -> Result<(), String> {
    // Do not follow an app-provided symlink when writing a generated artifact.
    let mut dir = root.to_owned();
    for part in path.parent().unwrap().strip_prefix(root).unwrap() {
        dir.push(part);
        if dir.is_symlink() {
            return Err(format!(
                "{}: unexpected catalog directory symlink",
                dir.display()
            ));
        }
        if !dir.exists() {
            fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    if path.is_symlink() {
        return Err(format!("{}: unexpected catalog symlink", path.display()));
    }
    let bytes = serde_json::to_vec_pretty(catalog).map_err(|e| e.to_string())?;
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

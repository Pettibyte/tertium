//! Validate screen messages with the pinned A2UI schema and local catalog resources.

use crate::controls::{Catalog, basic_registry};
use jsonschema::{Resource, Validator};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
use url::Url;

const MESSAGE: &str =
    include_str!("../../../vendor/a2ui/specification/v1_0/json/agent_to_renderer.json");
const COMMON: &str = include_str!("../../../vendor/a2ui/specification/v1_0/json/common_types.json");
const CATALOG_DEFINITION: &str =
    include_str!("../../../vendor/a2ui/specification/v1_0/json/catalog_definition.json");

const MESSAGE_URI: &str = "https://a2ui.org/specification/v1_0/agent_to_renderer.json";
pub(super) const COMMON_URI: &str = "https://a2ui.org/specification/v1_0/common_types.json";
const CATALOG_SLOT: &str = "https://a2ui.org/specification/v1_0/catalog.json";
pub(super) const BASIC_URI: &str =
    "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json";

#[derive(Debug)]
pub(super) struct Schemas {
    validator: Validator,
    pub(super) options: jsonschema::ValidationOptions,
    pub(super) common: Value,
    pub(super) catalogs: BTreeMap<String, Catalog>,
}

fn schemas() -> Result<&'static Schemas, String> {
    static SCHEMAS: OnceLock<Result<Schemas, String>> = OnceLock::new();
    SCHEMAS
        .get_or_init(|| Schemas::build(basic_registry()?))
        .as_ref()
        .map_err(Clone::clone)
}

/// Function calls use the pinned Basic Catalog, including in mixed surfaces.
pub(super) fn function(name: &str) -> Result<&'static Value, String> {
    let registry = schemas()?;
    if name == "@index" {
        return Ok(&registry.common["$defs"]["IndexSystemFunction"]);
    }
    registry.catalogs[BASIC_URI].schema["functions"]
        .get(name)
        .ok_or_else(|| format!("unknown catalog function {name:?}"))
}

fn parse(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|e| e.to_string())
}

/// Validate a helper catalog before adding it to the schema registry.
pub(super) fn validate_catalog(value: Value) -> Result<(String, Value), String> {
    let id = value["catalogId"]
        .as_str()
        .ok_or("catalogId must be a string")?;
    let uri = Url::parse(id).map_err(|_| "catalogId must be an absolute URI")?;
    if uri.fragment().is_some() || value["$id"].as_str() != Some(id) {
        return Err("catalogId cannot have a fragment and must match $id".into());
    }
    if matches!(id, COMMON_URI | MESSAGE_URI | CATALOG_SLOT) {
        return Err(format!(
            "catalogId {id:?} is reserved for the A2UI specification"
        ));
    }
    if value["protocolVersion"] != "1.0" {
        return Err("expected catalog protocolVersion 1.0".into());
    }
    let definitions = value["components"]
        .as_object()
        .filter(|items| !items.is_empty())
        .ok_or("expected a nonempty components object")?;
    if definitions.keys().any(String::is_empty) {
        return Err("component names must not be empty".into());
    }
    static VALIDATOR: OnceLock<Result<Validator, String>> = OnceLock::new();
    let validator = VALIDATOR
        .get_or_init(|| {
            // The catalog meta-schema only uses Extensions from the common schema.
            // Leave the screen and function catalog slot out of this registry.
            let common = parse(COMMON)?;
            let extensions = json!({"$defs": {"Extensions": common["$defs"]["Extensions"]}});
            jsonschema::draft202012::options()
                .with_resource(COMMON_URI, resource(extensions)?)
                .build(&parse(CATALOG_DEFINITION)?)
                .map_err(|e| e.to_string())
        })
        .as_ref()
        .map_err(Clone::clone)?;
    validator
        .validate(&value)
        .map_err(|error| format!("A2UI catalog schema at {}: {error}", error.instance_path))?;
    Ok((id.to_owned(), value))
}

fn resource(schema: Value) -> Result<Resource, String> {
    Resource::from_contents(schema).map_err(|e| e.to_string())
}

impl Schemas {
    /// Compile the complete registry without loading any remote resources.
    pub(super) fn build(mut catalogs: BTreeMap<String, Catalog>) -> Result<Self, String> {
        let message = parse(MESSAGE)?;
        let mut common = parse(COMMON)?;
        // Close the function envelope directly. The validator's lazy annotation pass
        // loses the catalog URI and repeatedly evaluates nested calls. Leave both
        // allOf checks in place for the function name, arguments and catalog ID.
        let mut fields = common["$defs"]["FunctionCommon"]["properties"].clone();
        fields["args"] = json!(true);
        let call = common["$defs"]["FunctionCall"]
            .as_object_mut()
            .expect("pinned call envelope");
        call.remove("unevaluatedProperties");
        call.insert("properties".into(), fields);
        call.insert("additionalProperties".into(), json!(false));
        for catalog in catalogs.values_mut() {
            rebase_common(&mut catalog.schema);
        }

        // The protocol supplies a catalog slot. Route its component reference to the
        // selected definition without changing the original catalog files or envelope.
        let mut branches = Vec::new();
        for (uri, catalog) in &catalogs {
            for name in catalog.schema["components"]
                .as_object()
                .expect("pinned catalog components")
                .keys()
            {
                branches.push(json!({
                    "if": {
                        "required": ["component", "@catalogId"],
                        "properties": {"component": {"const": name}, "@catalogId": {"const": uri}}
                    },
                    "then": {"$ref": format!("{uri}#/components/{}", fragment_token(name))}
                }));
            }
        }
        let slot = json!({"$id": CATALOG_SLOT, "$defs": {
            "anyComponent": {"allOf": branches},
            "anyFunction": {"$ref": format!("{BASIC_URI}#/$defs/anyFunction")}
        }});
        let mut options = jsonschema::draft202012::options()
            .with_resource(MESSAGE_URI, resource(message)?)
            .with_resource(COMMON_URI, resource(common.clone())?)
            .with_resource(CATALOG_SLOT, resource(slot)?);
        for (uri, value) in &catalogs {
            options = options.with_resource(uri, resource(value.schema.clone())?);
        }
        let validator = options
            .build(&json!({"$ref": format!("{MESSAGE_URI}#/$defs/CreateSurfaceMessage")}))
            .map_err(|e| format!("cannot load A2UI schemas: {e}"))?;
        Ok(Self {
            validator,
            options,
            common,
            catalogs,
        })
    }
}

pub(super) fn fragment_token(token: &str) -> String {
    use std::fmt::Write;
    let mut fragment = String::new();
    for byte in token.bytes() {
        match byte {
            b'~' => fragment.push_str("~0"),
            b'/' => fragment.push_str("~1"),
            b'-' | b'.' | b'_' => fragment.push(char::from(byte)),
            byte if byte.is_ascii_alphanumeric() => fragment.push(char::from(byte)),
            byte => write!(fragment, "%{byte:02X}").expect("write to string"),
        }
    }
    fragment
}

// Catalog files are at different URLs from the specification's common types.
fn rebase_common(value: &mut Value) {
    match value {
        Value::Object(obj) => {
            if let Some(fragment) = obj
                .get("$ref")
                .and_then(Value::as_str)
                .and_then(|reference| reference.strip_prefix("common_types.json"))
            {
                obj.insert("$ref".into(), json!(format!("{COMMON_URI}{fragment}")));
            }
            obj.values_mut().for_each(rebase_common);
        }
        Value::Array(array) => array.iter_mut().for_each(rebase_common),
        _ => {}
    }
}

fn catalog<'a>(schemas: &'a Schemas, id: &str) -> Result<&'a Value, String> {
    schemas
        .catalogs
        .get(id)
        .map(|catalog| &catalog.schema)
        .ok_or_else(|| format!("unknown catalog {id:?}"))
}

pub(super) fn validate<'a>(
    message: &Value,
    local: Option<&'a Schemas>,
) -> Result<&'a Schemas, String> {
    let schemas = match local {
        Some(schemas) => schemas,
        None => schemas().map_err(|error| format!("cannot load pinned A2UI schemas: {error}"))?,
    };
    let mut instance = message.clone();
    let surface = &message["createSurface"];
    let default = surface.get("catalogId").and_then(Value::as_str);
    if let Some(id) = default {
        catalog(schemas, id)?;
    }
    if let Some(components) = instance
        .pointer_mut("/createSurface/components")
        .and_then(Value::as_array_mut)
    {
        for (i, component) in components.iter_mut().enumerate() {
            let Some(obj) = component.as_object_mut() else {
                continue;
            };
            let label = obj.get("id").and_then(Value::as_str).map_or_else(
                || format!("component #{i}"),
                |id| format!("component {id:?}"),
            );
            let selected = match obj.get("@catalogId") {
                Some(value) => value
                    .as_str()
                    .ok_or_else(|| format!("A2UI schema: {label} @catalogId must be a string"))?,
                None => default.ok_or_else(|| {
                    format!("{label}: select a catalog with @catalogId or createSurface.catalogId")
                })?,
            };
            let definitions = catalog(schemas, selected).map_err(|e| format!("{label}: {e}"))?;
            let kind = obj
                .get("component")
                .and_then(Value::as_str)
                .ok_or_else(|| format!("A2UI schema: {label} needs a string component name"))?;
            if definitions["components"].get(kind).is_none() {
                return Err(format!(
                    "{label}: {kind:?} is not defined in catalog {selected:?}"
                ));
            }
            // Apply the inherited ID only to this validation copy.
            let selected = selected.to_owned();
            obj.entry("@catalogId").or_insert(Value::String(selected));
        }
    }
    if let Err(error) = schemas.validator.validate(&instance) {
        let location = error.instance_path.as_str();
        let id = location
            .strip_prefix("/createSurface/components/")
            .and_then(|rest| rest.split('/').next()?.parse::<usize>().ok())
            .and_then(|i| surface["components"][i]["id"].as_str());
        let label = id.map_or_else(String::new, |id| format!(" for component {id:?}"));
        return Err(format!("A2UI schema{label} at {location}: {error}"));
    }
    Ok(schemas)
}

//! Extract graph edges and typed uses from an already validated A2UI component.
//! Only canonical schema references confer protocol roles, never control names.

use crate::{
    controls::ControlComponent,
    schema::{COMMON_URI, Schemas, fragment_token},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use url::Url;

/// Protocol uses extracted once, then checked in each applicable model scope.
#[derive(Default)]
pub(super) struct Uses<'a> {
    pub edges: Vec<Edge<'a>>,
    pub bindings: Vec<(String, &'a Value, Value)>,
    pub actions: Vec<(&'a str, Action<'a>)>,
}

/// A child reference, optionally evaluated once per item at a template path.
pub(super) struct Edge<'a> {
    pub child: &'a str,
    pub template: Option<&'a str>,
}

/// Standard actions supply context expressions; named actions emit a typed payload.
pub(super) enum Action<'a> {
    Context(&'a Value),
    Payload {
        property: String,
        descriptor: &'a Value,
    },
}

struct Walker<'a> {
    schemas: &'a Schemas,
    catalog: &'a str,
    registration: Option<&'a ControlComponent>,
    uses: Uses<'a>,
}

/// Inspect the selected catalog entry together with the protocol's shared properties.
pub(super) fn inspect<'a>(
    schemas: &'a Schemas,
    catalog: &'a str,
    kind: &str,
    value: &'a Value,
    registration: Option<&'a ControlComponent>,
) -> Result<Uses<'a>, String> {
    let mut walker = Walker {
        schemas,
        catalog,
        registration,
        uses: Uses::default(),
    };
    let component = Location {
        uri: format!("{catalog}#/components/{}", fragment_token(kind)),
        schema: &schemas.catalogs[catalog].schema["components"][kind],
    };
    let common = Location {
        uri: format!("{COMMON_URI}#/$defs/ComponentCommon"),
        schema: &schemas.common["$defs"]["ComponentCommon"],
    };
    walker.visit(value, vec![component, common], "", "")?;
    Ok(walker.uses)
}

// Retain the resource and pointer when a local reference changes the current schema.
struct Location<'a> {
    uri: String,
    schema: &'a Value,
}

impl<'a> Location<'a> {
    fn child(&self, key: &str, schema: &'a Value) -> Self {
        // Callers escape property tokens separately from schema keywords.
        Self {
            uri: format!("{}/{key}", self.uri),
            schema,
        }
    }
}

impl<'a> Walker<'a> {
    fn expand(
        &self,
        value: &Value,
        mut pending: Vec<Location<'a>>,
    ) -> Result<Vec<Location<'a>>, String> {
        // Guard references per instance, so recursive schemas still inspect nested values.
        let mut seen = BTreeSet::new();
        let mut applicable = Vec::new();
        while let Some(location) = pending.pop() {
            if !seen.insert(location.uri.clone()) {
                continue;
            }
            let schema = location.schema;
            if let Some(reference) = schema["$ref"].as_str() {
                let mut target = Url::parse(&location.uri)
                    .and_then(|base| base.join(reference))
                    .map_err(|e| e.to_string())?;
                let uri = target.to_string();
                let pointer = target.fragment().unwrap_or("").to_owned();
                target.set_fragment(None);
                let resource = if target.as_str() == COMMON_URI {
                    Some(&self.schemas.common)
                } else {
                    self.schemas
                        .catalogs
                        .get(target.as_str())
                        .map(|entry| &entry.schema)
                };
                let schema = resource
                    .and_then(|doc| doc.pointer(&pointer))
                    .ok_or_else(|| format!("unresolved schema reference {uri}"))?;
                pending.push(Location { uri, schema });
            }
            // Canonical dynamic and protocol values have their own semantics. Do not
            // reinterpret a child template or event context as ordinary properties.
            if !matches!(
                role(&location.uri),
                Some(
                    "ChildList"
                        | "Action"
                        | "DynamicString"
                        | "DynamicBoolean"
                        | "DynamicNumber"
                        | "DynamicStringList"
                        | "DynamicValue"
                        | "FunctionCall"
                )
            ) {
                for keyword in ["allOf", "oneOf", "anyOf"] {
                    if let Some(branches) = schema[keyword].as_array() {
                        for (index, branch) in branches.iter().enumerate() {
                            let child = location.child(&format!("{keyword}/{index}"), branch);
                            // Reuse the protocol registry so branch-local references resolve identically.
                            if keyword == "allOf"
                                || self
                                    .schemas
                                    .options
                                    .build(&json!({"$ref":child.uri}))
                                    .map_err(|e| e.to_string())?
                                    .is_valid(value)
                            {
                                pending.push(child);
                            }
                        }
                    }
                }
            }
            applicable.push(location);
        }
        Ok(applicable)
    }

    fn visit(
        &mut self,
        value: &'a Value,
        schemas: Vec<Location<'a>>,
        property: &str,
        path: &str,
    ) -> Result<(), String> {
        let locations = self.expand(value, schemas)?;
        let mut expected = self
            .registration
            .and_then(|reg| reg.bindings.get(path))
            .cloned();
        let mut named = false;
        let mut standard = false;
        for location in &locations {
            // Only a package-local named action carries private payload metadata.
            named |= location.uri.strip_prefix(self.catalog) == Some("#/$defs/NamedAction");
            let ty = match role(&location.uri) {
                Some("ComponentId") => {
                    self.uses.edges.push(Edge {
                        child: value.as_str().expect("validated ID"),
                        template: None,
                    });
                    return Ok(());
                }
                Some("ChildList") => {
                    if let Some(ids) = value.as_array() {
                        self.uses.edges.extend(ids.iter().map(|id| Edge {
                            child: id.as_str().expect("validated ID"),
                            template: None,
                        }));
                    } else {
                        self.uses.edges.push(Edge {
                            child: value["componentId"].as_str().expect("validated template"),
                            template: value["path"].as_str(),
                        });
                    }
                    return Ok(());
                }
                Some("Action") => {
                    standard = true;
                    continue;
                }
                Some("DynamicString") => json!("string"),
                Some("CheckRule/properties/condition") if value.get("@call").is_some() => {
                    json!("condition")
                }
                Some("DynamicBoolean" | "CheckRule/properties/condition") => json!("boolean"),
                Some("DynamicNumber") => json!("number"),
                Some("DynamicStringList") => json!(["string"]),
                _ => continue,
            };
            if expected.as_ref().is_some_and(|prior| prior != &ty) {
                return Err(format!("{path}: ambiguous binding type"));
            }
            expected = Some(ty);
        }
        let payload = self.registration.and_then(|reg| reg.events.get(property));
        if standard {
            if named || payload.is_some() {
                return Err(format!("{path}: ambiguous event type"));
            }
            if let Some(call) = value.get("functionCall") {
                // Renderer actions have no Rust handler or dispatch source.
                self.uses
                    .bindings
                    .push((path.to_owned(), call, json!("void")));
                return Ok(());
            }
            let event = &value["event"];
            self.uses
                .actions
                .push((action_name(event)?, Action::Context(event)));
            return Ok(());
        }
        if value.get("@call").is_some() || value.get("@path").is_some() {
            let ty = expected.ok_or_else(|| format!("{path}: binding needs a type descriptor"))?;
            self.uses.bindings.push((path.to_owned(), value, ty));
            return Ok(());
        }
        if let Some(items) = value.as_array() {
            for (i, item) in items.iter().enumerate() {
                let schemas = locations
                    .iter()
                    .filter_map(|loc| loc.schema.get("items").map(|s| loc.child("items", s)))
                    .collect();
                self.visit(item, schemas, property, &format!("{path}[{i}]"))?;
            }
        }
        if let Some(fields) = value.as_object() {
            let mut prefix = path.to_owned();
            if named {
                let name = action_name(value)?;
                let descriptor = payload
                    .filter(|ty| ty.is_object())
                    .ok_or_else(|| format!("{path}: event needs a payload type descriptor"))?;
                self.uses.actions.push((
                    name,
                    Action::Payload {
                        property: path.to_owned(),
                        descriptor,
                    },
                ));
                prefix = format!("{path}: action {name:?}");
            }
            for (key, child) in fields {
                // ComponentCommon.id defines this node; it is not a child edge.
                if path.is_empty()
                    && matches!(
                        key.as_str(),
                        "id" | "component" | "@catalogId" | "@metadata"
                    )
                {
                    continue;
                }
                let next = locations
                    .iter()
                    .filter_map(|loc| {
                        loc.schema["properties"]
                            .get(key)
                            .map(|s| loc.child(&format!("properties/{}", fragment_token(key)), s))
                    })
                    .collect();
                let field = if path.is_empty() { key } else { property };
                let label = if prefix.is_empty() {
                    key.to_owned()
                } else {
                    format!("{prefix}: {key}")
                };
                self.visit(child, next, field, &label)?;
            }
        }
        Ok(())
    }
}

fn role(uri: &str) -> Option<&str> {
    // A similarly named definition in another resource has no protocol meaning.
    uri.strip_prefix(COMMON_URI)?.strip_prefix("#/$defs/")
}

fn action_name(action: &Value) -> Result<&str, String> {
    // A dispatch entry must have a usable name even for custom schema definitions.
    action["name"]
        .as_str()
        .filter(|name| !name.is_empty())
        .ok_or_else(|| "action name must not be empty".into())
}

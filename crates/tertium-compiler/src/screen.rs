//! Check a Web screen in three passes: A2UI schema, component graph, and Rust types.
//!
//! The schema checks the wire format. This module checks what the Web host can
//! render and whether each binding or action agrees with the Rust contract.

use crate::{
    controls::{ControlComponent, renderer_support},
    project::Project,
    schema,
    walker::{self, Action, Uses},
};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

/// Validate one A2UI v1.0 `createSurface` message for Web.
///
/// The Rust contract has a `model` descriptor and an `actions` object. Each action
/// maps parameter names to descriptors. Descriptors are scalar names (`string`,
/// `boolean`, `number`, `integer`), objects of field descriptors, or one-element
/// arrays of item descriptors. No model instance is needed to check a screen.
pub fn check_screen(path: &Path, surface: &Value, contract: &Value) -> Result<(), String> {
    check(None, surface, contract).map_err(|e| format!("{}: {e}", path.display()))
}

/// Validate a screen using the project's local catalogs and checked renderer support.
pub fn check_project_screen(
    project: &Project,
    path: &Path,
    surface: &Value,
    contract: &Value,
) -> Result<(), String> {
    check(Some(project), surface, contract).map_err(|e| format!("{}: {e}", path.display()))
}

/// Return checked action names and their source component IDs for dispatch generation.
/// This step does not need a compiled Rust contract; use `check_project_screen`
/// to check the handler arguments and other bindings against that contract.
pub fn action_sources(
    project: &Project,
    path: &Path,
    surface: &Value,
) -> Result<BTreeMap<String, String>, String> {
    prepare(Some(project), surface)
        .map(|(_, sources)| sources)
        .map_err(|e| format!("{}: {e}", path.display()))
}

type Nodes<'a> = BTreeMap<&'a str, Node<'a>>;
type Sources = BTreeMap<String, String>;

struct Node<'a> {
    catalog: &'a str,
    kind: &'a str,
    uses: Uses<'a>,
}

fn prepare<'a>(
    project: Option<&'a Project>,
    message: &'a Value,
) -> Result<(Nodes<'a>, Sources), String> {
    // Include the selected targets in schema errors, even before resolving a control.
    let targets: Vec<_> = project.map_or_else(
        || vec!["web"],
        |p| p.targets.iter().map(String::as_str).collect(),
    );
    let schemas = schema::validate(
        message,
        project.and_then(|project| project.schemas.as_ref()),
    )
    .map_err(|error| format!("{error} (target {})", targets.join(", ")))?;
    if message["createSurface"].get("dataModel").is_some() {
        return Err(
            "createSurface.dataModel is not allowed; Rust supplies the initial model".into(),
        );
    }
    let components = message["createSurface"]["components"]
        .as_array()
        .ok_or("createSurface needs a components list with a root component")?;
    let default = message["createSurface"]["catalogId"].as_str();
    let mut nodes = BTreeMap::new();
    for value in components {
        let id = value["id"].as_str().expect("schema checked id");
        let kind = value["component"]
            .as_str()
            .expect("catalog checked component");
        let catalog = value["@catalogId"]
            .as_str()
            .or(default)
            .expect("checked catalog ID");
        if id.is_empty() {
            return Err("component ID must not be empty".into());
        }
        // Resolve the catalog first: component names need only be unique within it.
        let package = schemas.catalogs[catalog].package;
        let extension =
            package.and_then(|index| project?.controls.get(index)?.components.get(kind));
        check_support(catalog, kind, package.is_none(), extension, &targets)
            .map_err(|e| format!("component {id:?}: {e}"))?;
        let uses = walker::inspect(schemas, catalog, kind, value, extension)
            .map_err(|e| format!("component {id:?} ({catalog}, {kind}): {e}"))?;
        let node = Node {
            catalog,
            kind,
            uses,
        };
        if nodes.insert(id, node).is_some() {
            return Err(format!("duplicate component ID {id:?}"));
        }
    }
    // Reject broken links and cycles before the binding walk follows child references.
    check_graph(&nodes)?;

    let mut sources = BTreeMap::new();
    // Generated dispatch registers exactly one source component per action name.
    for (&id, node) in &nodes {
        for &(name, _) in &node.uses.actions {
            if let Some(prior) = sources.insert(name.to_owned(), id.to_owned()) {
                return Err(format!(
                    "component {id:?}: duplicate action {name:?} is also used by component {prior:?}"
                ));
            }
        }
    }
    Ok((nodes, sources))
}

fn check_support(
    catalog: &str,
    kind: &str,
    builtin: bool,
    extension: Option<&ControlComponent>,
    targets: &[&str],
) -> Result<(), String> {
    let mut verified = false;
    for target in targets {
        // A declared entry point is necessary even when the host gate is open.
        if !builtin && !extension.is_some_and(|reg| reg.implementations.contains_key(*target)) {
            return Err(format!(
                "{kind} in catalog {catalog:?} has no implementation for target {target}"
            ));
        }
        // An entry point is not proof that an unverified host can use it.
        let support = &renderer_support()[*target];
        if !support.verified {
            continue;
        }
        verified = true;
        // Schema validation has already checked the component name in this catalog.
        if builtin && !support.catalogs.contains(catalog) {
            return Err(format!(
                "catalog {catalog:?} is not supported for target {target}"
            ));
        }
    }
    if !verified {
        return Err(format!(
            "{kind} cannot be checked: renderer support is unverified for target {}",
            targets.join(", ")
        ));
    }
    Ok(())
}

fn check(project: Option<&Project>, message: &Value, contract: &Value) -> Result<(), String> {
    let (nodes, _) = prepare(project, message)?;
    // Check the Rust descriptors before using them to resolve paths or compare types.
    let model = contract
        .get("model")
        .ok_or("Rust contract needs a model descriptor")?;
    descriptor(model).map_err(|e| format!("Rust contract model: {e}"))?;
    let actions = contract["actions"]
        .as_object()
        .ok_or("Rust contract actions must be an object")?;
    for (action, params) in actions {
        if !params.is_object() {
            return Err(format!(
                "Rust contract action {action:?} must map parameter names to descriptors"
            ));
        }
        descriptor(params).map_err(|e| format!("Rust contract action {action:?}: {e}"))?;
    }

    // The root starts in page scope. A template can give its child an item scope.
    let mut pending = vec![("root", model)];
    let mut checked = BTreeSet::new();
    while let Some((id, scope)) = pending.pop() {
        // A shared subtree can have different types in different template scopes.
        if !checked.insert((id, std::ptr::from_ref(scope))) {
            continue;
        }
        let node = &nodes[id];
        let context = Bindings {
            model,
            scope,
            actions,
        };
        context
            .check_node(node)
            .map_err(|e| format!("component {id:?} ({}, {}): {e}", node.catalog, node.kind))?;
        for edge in node.uses.edges.iter().rev() {
            // A template path selects a list. Its child uses the list's item type.
            let scope = if let Some(path) = edge.template {
                let target = context
                    .resolve(path)
                    .map_err(|e| format!("component {id:?} ChildList: {e}"))?;
                target.get(0).ok_or_else(|| format!("component {id:?} ChildList binding {path:?}: expected a list, found {target}"))?
            } else {
                scope
            };
            pending.push((edge.child, scope));
        }
    }
    Ok(())
}

fn check_graph(nodes: &Nodes<'_>) -> Result<(), String> {
    if !nodes.contains_key("root") {
        return Err("missing root component with ID \"root\"".into());
    }
    // A finish entry keeps each node active until all its descendants are checked.
    // An edge to an active node is a cycle. An edge to a finished node is reuse.
    let mut pending = vec![("root", false)];
    let mut active = BTreeSet::new();
    let mut done = BTreeSet::new();
    while let Some((id, finish)) = pending.pop() {
        if finish {
            active.remove(id);
            done.insert(id);
            continue;
        }
        if done.contains(id) {
            continue;
        }
        if !active.insert(id) {
            return Err(format!("component graph cycle at {id:?}"));
        }
        pending.push((id, true));
        for edge in nodes[id].uses.edges.iter().rev() {
            if !nodes.contains_key(edge.child) {
                return Err(format!(
                    "component {id:?} references missing child {:?}",
                    edge.child
                ));
            }
            pending.push((edge.child, false));
        }
    }
    // A valid definition can still be an orphan if no path from root reaches it.
    if let Some(id) = nodes.keys().find(|id| !done.contains(**id)) {
        return Err(format!("component {id:?} is unreachable from root"));
    }
    Ok(())
}

// Descriptors represent types, not values. A one-element array describes every item in a Vec.
pub(super) fn descriptor(value: &Value) -> Result<(), String> {
    match value {
        Value::String(kind)
            if matches!(kind.as_str(), "string" | "boolean" | "number" | "integer") =>
        {
            Ok(())
        }
        Value::Object(fields) => {
            for (key, field) in fields {
                descriptor(field).map_err(|e| format!("field {key:?}: {e}"))?;
            }
            Ok(())
        }
        Value::Array(items) if items.len() == 1 => descriptor(&items[0]),
        _ => Err(format!("invalid type descriptor {value}")),
    }
}

struct Bindings<'a> {
    model: &'a Value,
    scope: &'a Value,
    actions: &'a Map<String, Value>,
}

impl<'a> Bindings<'a> {
    fn resolve(&self, path: &str) -> Result<&'a Value, String> {
        // A leading slash starts at the page model, even inside a template.
        let mut current = if path.starts_with('/') {
            self.model
        } else {
            self.scope
        };
        // The Web data model treats '/' as the root and ignores empty segments.
        for raw in path.split('/').filter(|s| !s.is_empty()) {
            let token = pointer_segment(raw)
                .ok_or_else(|| format!("binding {path:?}: invalid pointer escape"))?;
            // Reject names that overlap with the JavaScript object prototype chain.
            if matches!(token.as_str(), "__proto__" | "prototype" | "constructor") {
                return Err(format!(
                    "binding {path:?}: segment {token:?} is not supported in portable bindings"
                ));
            }
            current = if let Some(fields) = current.as_object() {
                fields.get(&token)
            } else if let Some(items) = current.as_array() {
                // Vec descriptors fix the item type, not the runtime length.
                token
                    .parse::<usize>()
                    .ok()
                    .filter(|n| n.to_string() == token)
                    .map(|_| &items[0])
            } else {
                None
            }
            .ok_or_else(|| {
                format!("binding {path:?}: no field or list index {token:?} in the Rust model")
            })?;
        }
        Ok(current)
    }

    fn check_node(&self, node: &Node<'_>) -> Result<(), String> {
        // Resolve the same extracted uses again for each distinct template scope.
        for (property, value, expected) in &node.uses.bindings {
            self.check_value(value, expected)
                .map_err(|e| format!("{property}: {e}"))?;
        }
        for (name, action) in &node.uses.actions {
            self.check_action(name, action)
                .map_err(|e| format!("action {name:?}: {e}"))?;
        }
        Ok(())
    }

    fn check_action(&self, name: &str, action: &Action<'_>) -> Result<(), String> {
        let params = self
            .actions
            .get(name)
            .ok_or_else(|| format!("unknown Rust action {name:?}"))?;
        match action {
            Action::Context(event) => {
                if let Some(message) = event.get("userMessage") {
                    self.check_value(message, &Value::String("string".into()))
                        .map_err(|e| format!("userMessage: {e}"))?;
                }
                // An omitted context supplies no arguments.
                let empty = Value::Object(Map::new());
                check_object(
                    event.get("context").unwrap_or(&empty),
                    params.as_object().expect("checked action contract"),
                    self,
                )
            }
            Action::Payload {
                property,
                descriptor,
            } => {
                // The renderer supplies the payload, and the handler consumes it.
                if !compatible(descriptor, params) {
                    return Err(format!(
                        "{property}: event supplies {descriptor}, found handler parameters {params}"
                    ));
                }
                Ok(())
            }
        }
    }

    // The schema verifies literals and argument shape. Resolve dynamic arguments in
    // the same template scope as the caller, including nested functions in arrays.
    fn check_call(&self, call: &Value, expected: &Value) -> Result<(), String> {
        let name = call["@call"].as_str().ok_or("invalid function name")?;
        let function = schema::function(name)?;
        if call
            .get("catalogId")
            .is_some_and(|id| id != schema::BASIC_URI)
        {
            return Err(format!("{name}: unsupported function catalog"));
        }
        if name == "@index" && std::ptr::eq(self.scope, self.model) {
            return Err("@index requires a list template".into());
        }
        let result = &function["returnType"];
        let matches = match expected.as_str() {
            Some("condition") => result == "boolean" || result == "validationResult",
            Some("any") => result != "void",
            _ => compatible(result, expected),
        };
        if !matches {
            return Err(format!("{name}: expected {expected}, found {result}"));
        }
        if let Some(args) = call["args"].as_object() {
            for (key, value) in args {
                let spec = &function["properties"]["args"]["properties"][key];
                self.check_argument(spec, value)
                    .map_err(|e| format!("{name}.{key}: {e}"))?;
            }
        }
        Ok(())
    }

    fn check_argument(&self, spec: &Value, value: &Value) -> Result<(), String> {
        // Logical functions take a list of individually dynamic booleans.
        if let Some(items) = value.as_array() {
            for item in items {
                self.check_argument(&spec["items"], item)?;
            }
        } else if value.get("@path").is_some() || value.get("@call").is_some() {
            let ty = match spec["$ref"].as_str().and_then(|s| s.rsplit('/').next()) {
                Some("DynamicString") => "string",
                Some("DynamicBoolean") => "boolean",
                Some("DynamicNumber") => "number",
                // openUrl uses a union of URI literals, bindings and function calls.
                _ if spec["oneOf"][0]["format"] == "uri" => "string",
                _ => "any",
            };
            self.check_value(value, &Value::from(ty))?;
        }
        Ok(())
    }

    fn check_value(&self, value: &Value, expected: &Value) -> Result<(), String> {
        // Nested action context values may themselves be bindings.
        if value.get("@call").is_some() {
            return self.check_call(value, expected);
        }
        // A binding compares the declared source type. A literal checks the JSON value itself.
        if let Some(binding) = value.get("@path") {
            let path = binding
                .as_str()
                .filter(|_| value.as_object().is_some_and(|o| o.len() == 1))
                .ok_or("a binding must contain only a string @path")?;
            let actual = self.resolve(path)?;
            if expected == "any" || compatible(actual, expected) {
                return Ok(());
            }
            return Err(format!(
                "binding {path:?}: expected {expected}, found {actual}"
            ));
        }
        match expected {
            Value::Object(fields) => check_object(value, fields, self),
            Value::Array(items) if value.is_array() => {
                for (i, item) in value.as_array().expect("array").iter().enumerate() {
                    self.check_value(item, &items[0])
                        .map_err(|e| format!("item {i}: {e}"))?;
                }
                Ok(())
            }
            Value::String(kind)
                if match kind.as_str() {
                    "string" => value.is_string(),
                    "boolean" => value.is_boolean(),
                    "number" => value.is_number(),
                    "integer" => value.is_i64() || value.is_u64(),
                    _ => false,
                } =>
            {
                Ok(())
            }
            _ => Err(format!("expected {expected}, found {value}")),
        }
    }
}

fn check_object(
    value: &Value,
    expected: &Map<String, Value>,
    bindings: &Bindings<'_>,
) -> Result<(), String> {
    let fields = value
        .as_object()
        .ok_or_else(|| format!("expected an object, found {value}"))?;
    // Object checks require an exact field set at every nesting level.
    for key in fields.keys() {
        if !expected.contains_key(key) {
            return Err(format!("unexpected field {key:?}"));
        }
    }
    for (key, descriptor) in expected {
        let field = fields
            .get(key)
            .ok_or_else(|| format!("missing field {key:?}"))?;
        bindings
            .check_value(field, descriptor)
            .map_err(|e| format!("field {key:?}: {e}"))?;
    }
    Ok(())
}

// Compare nested type shapes. An integer can satisfy a number type, but not the reverse.
fn compatible(actual: &Value, expected: &Value) -> bool {
    match (actual, expected) {
        (Value::Object(a), Value::Object(e)) => {
            a.len() == e.len()
                && e.iter()
                    .all(|(key, ty)| a.get(key).is_some_and(|other| compatible(other, ty)))
        }
        (Value::Array(a), Value::Array(e)) => compatible(&a[0], &e[0]),
        (Value::String(a), Value::String(e)) => a == e || a == "integer" && e == "number",
        _ => false,
    }
}

fn pointer_segment(raw: &str) -> Option<String> {
    let mut chars = raw.chars();
    let mut decoded = String::new();
    while let Some(c) = chars.next() {
        decoded.push(if c != '~' {
            c
        } else {
            match chars.next()? {
                '0' => '~',
                '1' => '/',
                _ => return None,
            }
        });
    }
    Some(decoded)
}

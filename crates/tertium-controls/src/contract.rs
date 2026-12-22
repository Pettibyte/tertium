//! Build the A2UI schema and private compiler metadata from the same field declarations.

use std::marker::PhantomData;
#[doc(hidden)]
pub use tertium::Value;
use tertium::{PageModel, json};

/// A required data path that resolves to `T`.
pub struct Binding<T>(PhantomData<T>);
/// A literal, binding or function result of the given A2UI dynamic type.
pub struct Dynamic<T>(PhantomData<T>);
/// A reference to a single child component.
pub struct ComponentId;
/// A list of child IDs or a repeated template.
pub struct ChildList;
/// A renderer action with a name, a dynamic label and a typed event context.
pub struct NamedAction<T>(PhantomData<T>);

/// A component declaration. Use `#[derive(Control)]` on a named struct.
pub trait Control {
    /// Return the component's renderer paths and typed properties.
    fn definition() -> Definition;
}

/// Typed input to the catalog builder, populated by `Control`.
#[doc(hidden)]
pub struct Definition {
    /// Wire name of this component.
    pub name: &'static str,
    /// Target and source path relative to the declaring package.
    pub implementations: &'static [(&'static str, &'static str)],
    /// Required properties in declaration order.
    pub properties: Vec<(&'static str, Role)>,
}

/// The schema role and any type information not present on the wire.
#[doc(hidden)]
pub enum Role {
    /// A standard A2UI definition.
    Common(&'static str),
    /// A path with a model descriptor.
    Binding(Value),
    /// A named event with a payload descriptor.
    Event(Value),
    /// A list of named events with the same payload type.
    Events(Value),
}

/// A supported field type in a control declaration.
#[doc(hidden)]
pub trait Property {
    /// Resolve the role without constructing the field.
    fn describe() -> Role;
}

macro_rules! common {
    ($ty:ty, $name:literal) => {
        impl Property for $ty {
            fn describe() -> Role {
                // Keep the reference intact for the compiler's role walker.
                Role::Common($name)
            }
        }
    };
}
common!(ComponentId, "ComponentId");
common!(ChildList, "ChildList");
common!(Dynamic<bool>, "DynamicBoolean");
common!(Dynamic<String>, "DynamicString");
common!(Dynamic<Vec<String>>, "DynamicStringList");
common!(Dynamic<f64>, "DynamicNumber");

impl<T: PageModel> Property for Binding<T> {
    fn describe() -> Role {
        // DataBinding itself has no target type.
        Role::Binding(T::descriptor())
    }
}

impl<T: PageModel> Property for NamedAction<T> {
    fn describe() -> Role {
        // The action supplies its name at the call site, not in the payload.
        Role::Event(T::descriptor())
    }
}

impl<T: PageModel> Property for Vec<NamedAction<T>> {
    fn describe() -> Role {
        // All action choices share one event shape.
        Role::Events(T::descriptor())
    }
}

/// Export `catalog()` from the declaring crate. Only explicitly listed controls are included.
#[macro_export]
macro_rules! catalog {
    ($id:literal, [$($control:ty),+ $(,)?] $(,)?) => {
        /// Return the standard wire catalog and private build metadata.
        pub fn catalog() -> $crate::Value {
            $crate::package(env!("CARGO_MANIFEST_DIR"), $id, [$(<$control as $crate::Control>::definition()),+])
        }
    };
}

fn common_ref(name: &str) -> Value {
    // Use the same specification-relative references as the pinned catalog.
    json!({"$ref": format!("common_types.json#/$defs/{name}")})
}

/// Separate wire schemas from helper-only metadata before either leaves the package.
#[doc(hidden)]
pub fn package(root: &str, id: &str, definitions: impl IntoIterator<Item = Definition>) -> Value {
    let mut schemas = json!({});
    let mut metadata = json!({});
    let mut alternatives = Vec::new();
    for Definition {
        name,
        implementations,
        properties,
    } in definitions
    {
        assert!(
            schemas.get(name).is_none(),
            "{id}: duplicate component {name}"
        );
        let mut fields = json!({"component": {"const": name}});
        let mut required = vec!["component"];
        let mut private = json!({"implementations": {}, "bindings": {}, "events": {}});
        for &(target, path) in implementations {
            private["implementations"][target] = json!(path);
        }
        for (key, role) in properties {
            required.push(key);
            let event = json!({"$ref": "#/$defs/NamedAction"});
            fields[key] = match role {
                Role::Common(reference) => common_ref(reference),
                Role::Binding(descriptor) => {
                    private["bindings"][key] = descriptor;
                    common_ref("DataBinding")
                }
                Role::Event(payload) => {
                    private["events"][key] = payload;
                    event
                }
                Role::Events(payload) => {
                    private["events"][key] = payload;
                    json!({"type":"array", "items":event})
                }
            };
        }
        schemas[name] = json!({"type":"object", "properties":fields, "required":required});
        metadata[name] = private;
        alternatives.push(json!({"$ref":format!("#/components/{name}")}));
    }
    // Only the catalog object goes to the A2UI renderer.
    json!({
        "root": root, "components": metadata,
        "catalog": {
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "$id": id, "catalogId": id, "protocolVersion": "1.0",
            "components": schemas,
            "$defs": {
                "anyComponent": {"oneOf": alternatives, "discriminator": {"propertyName":"component"}},
                "anyFunction": {"not": {}},
                "NamedAction": {
                    "type": "object",
                    "properties": {
                        "name": {"type":"string", "minLength":1},
                        "label": common_ref("DynamicString")
                    },
                    "required": ["name", "label"], "additionalProperties": false
                }
            }
        }
    })
}

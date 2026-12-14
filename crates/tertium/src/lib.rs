//! Typed page controllers for Tertium. The session owns dispatch and host requests.
//!
//! ```
//! use tertium::{ActionContext, PageAccess, PageModel, serde};
//! type App = ();
//! #[derive(Default, Clone, PartialEq, PageModel, serde::Serialize)]
//! #[serde(crate = "tertium::serde")]
//! struct Model { status: String }
//! struct Page;
//!
//! #[tertium::page(access = PageAccess::Public, model = Model)]
//! impl Page {
//!     async fn load(ctx: ActionContext<Model>) {
//!         ctx.update(|m| m.status = "Ready".into());
//!     }
//!     async fn submit(ctx: ActionContext<Model>, message: String) {
//!         ctx.update(|m| m.status = message);
//!     }
//! }
//! # fn main() {}
//! ```
//!
//! The compiler checks field names and assignment types:
//!
//! ```compile_fail
//! #[derive(Clone)] struct Model { status: String }
//! fn edit(ctx: tertium::ActionContext<Model>, message: String) {
//!     ctx.update(|m| m.statsu = message);
//! }
//! ```
//!
//! ```compile_fail
//! #[derive(Clone)] struct Model { rows: Vec<String> }
//! fn edit(ctx: tertium::ActionContext<Model>) {
//!     ctx.update(|m| m.rows = false);
//! }
//! ```
//!
//! A borrowed field cannot escape a synchronous read:
//!
//! ```compile_fail
//! struct Model { status: String }
//! fn leak(ctx: &tertium::ActionContext<Model>) -> &String {
//!     ctx.read(|m| &m.status)
//! }
//! ```
//!
//! The action payload must describe a supported wire type:
//!
//! ```compile_fail
//! use tertium::{ActionContext, PageAccess, PageModel, serde};
//! type App = ();
//! #[derive(Default, Clone, PartialEq, PageModel, serde::Serialize)]
//! #[serde(crate = "tertium::serde")]
//! struct Model { status: String }
//! struct Page;
//! #[tertium::page(access = PageAccess::Public, model = Model)]
//! impl Page {
//!     async fn submit(ctx: ActionContext<Model>, bad: std::time::Duration) {}
//! }
//! # fn main() {}
//! ```
//!
//! Renames would put the serialized seed and compiler contract out of sync:
//!
//! ```compile_fail
//! #[derive(tertium::PageModel, tertium::serde::Serialize)]
//! #[serde(crate = "tertium::serde", rename_all = "camelCase")]
//! struct Model { current_status: String }
//! ```

mod context;
mod state;

pub use context::{ActionContext, RequestError, StartupContext, Storage, StorageError, System};
/// Serde reexport for generated payloads and app types.
pub use serde;
/// JSON types and constructor for the compiler contract.
pub use serde_json::{Map, Value, json};
pub use tertium_macros::{PageModel, page};
pub use tertium_session::{
    AccessDecision, DrawerLabels, Lifecycle, Route, RouteSpec, RouteTable, SessionError,
    StartupHook, TertiumAppSession, ThemeMode,
};

/// Access policy declared by a page. An authenticated page supplies a policy hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageAccess {
    /// The route does not require sign-in.
    Public,
    /// The route requires sign-in.
    Authenticated,
}

/// Describes a model field or action parameter to the page compiler.
/// Derive this for structs with named fields. Use the same names for serialization.
pub trait PageModel {
    /// Return a scalar name, an object of named fields, or a one-element array
    /// that describes the element type of a list.
    fn descriptor() -> Value;
}

// These names are part of the compiler contract; do not use Rust type names.
macro_rules! scalar_descriptors {
    ($kind:literal: $($ty:ty),+ $(,)?) => {
        $(impl PageModel for $ty {
            fn descriptor() -> Value {
                // The compiler checks the scalar kind, not the Rust width.
                Value::String($kind.into())
            }
        })+
    };
}

scalar_descriptors!("string": String);
scalar_descriptors!("boolean": bool);
scalar_descriptors!("number": f32, f64);
scalar_descriptors!("integer": i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

impl<T: PageModel> PageModel for Vec<T> {
    fn descriptor() -> Value {
        // One descriptor describes all rows, even in an empty list.
        Value::Array(vec![T::descriptor()])
    }
}

/// Support for generated code. Not part of the app-facing API.
#[doc(hidden)]
pub mod __private {
    pub use crate::state::{AppState, Changes, PageFactory};
    use serde::de::{Deserialize, Deserializer, MapAccess, Visitor, value::MapAccessDeserializer};
    pub use serde_json;
    use std::{fmt, marker::PhantomData};

    /// Restrict generated payloads to maps. Serde structs also accept positional arrays.
    pub struct NamedPayload<T>(pub T);

    impl<'de, T: Deserialize<'de>> Deserialize<'de> for NamedPayload<T> {
        fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
            // Require a map before delegating to the generated struct.
            struct MapOnly<T>(PhantomData<T>);

            impl<'de, T: Deserialize<'de>> Visitor<'de> for MapOnly<T> {
                type Value = NamedPayload<T>;

                fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    // Name the expected wire shape in decoding errors.
                    f.write_str("an action context object")
                }

                fn visit_map<M: MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
                    // Preserve the payload's own field checks.
                    T::deserialize(MapAccessDeserializer::new(map)).map(NamedPayload)
                }
            }

            deserializer.deserialize_map(MapOnly(PhantomData))
        }
    }
}

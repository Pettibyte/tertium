//! Disposable compiler probe page: one surface exercising all 18 basic controls
//! and all 14 catalog functions. Written to observe compiler acceptance only.

use crate::App;
use tertium::{ActionContext, PageAccess};

/// One bound field per data-model slot the page exercises.
#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    name: String,
    email: String,
    age: i32,
    city: String,
    agree: bool,
    choice: String,
    level: i32,
    when: String,
    rows: Vec<Row>,
    image: String,
    video: String,
    audio: String,
    link: String,
}

/// List template item shape.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Row {
    id: String,
    label: String,
}

type Ctx = ActionContext<Model, App>;
struct CatalogProbe;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl CatalogProbe {
    /// Prove the payload button's context reaches the handler.
    async fn button_payload(_ctx: Ctx) {}

    /// Prove a repeated list row action resolves.
    async fn list_row_tap(_ctx: Ctx, _label: String) {}

    /// Modal trigger event.
    async fn open_modal(_ctx: Ctx) {}
}
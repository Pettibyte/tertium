//! Fixture page for the basic-catalog web checklist.
//! The page model backs every binding; the actions prove payloads and bound updates.

use tertium::{ActionContext, PageAccess, PageModel};

/// One repeated list row. The template binds `label` and the row action binds `id`.
#[derive(Clone, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Row {
    id: String,
    label: String,
}

/// The manual Default gives the first render observable initial values.
#[derive(Clone, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    label: String,
    status: String,
    rows: Vec<Row>,
    name: String,
    subscribe: bool,
    size: Vec<String>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            label: "Initial label".into(),
            status: "Ready".into(),
            rows: vec![
                Row { id: "r1".into(), label: "First row".into() },
                Row { id: "r2".into(), label: "Second row".into() },
            ],
            name: "Ada".into(),
            subscribe: false,
            size: vec!["s".into()],
        }
    }
}

struct Fixture;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl Fixture {
    /// Submit proves the Button payload reaches the handler and updates bound text.
    fn submit(ctx: ActionContext<Model>, name: String, subscribe: bool, size: Vec<String>) {
        ctx.update(|model| {
            model.label = format!("Submitted: {name}");
            model.status = format!("subscribe={subscribe} size={:?}", size);
        });
    }

    /// A row action removes exactly the row whose id arrived in the payload.
    fn remove_row(ctx: ActionContext<Model>, id: String) {
        ctx.update(|model| {
            let before = model.rows.len();
            model.rows.retain(|row| row.id != id);
            model.status = if model.rows.len() < before {
                format!("Removed {id}")
            } else {
                format!("Missing {id}")
            };
        });
    }
}
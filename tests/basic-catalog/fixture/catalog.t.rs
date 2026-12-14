//! Drive the same catalog interactions through both generated hosts.
use tertium::{ActionContext, PageAccess, PageModel};

#[derive(Clone, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    volume: f64,
    date: String,
    choices: Vec<String>,
    active: bool,
    alpha: String,
    email: String,
    result: String,
}

impl Default for Model {
    fn default() -> Self {
        // Nonempty inputs let validation tests change one condition at a time.
        Self {
            volume: 40.0, date: "2025-01-15".into(), choices: vec!["a".into()],
            active: false, alpha: "ABC".into(), email: "a@example.org".into(), result: "Ready".into(),
        }
    }
}

struct CatalogPage;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl CatalogPage {
    fn load(ctx: ActionContext<Model>) {
        // Fix the starting locale independently of the test device.
        ctx.set_language_tag("en-US");
    }

    fn submit(ctx: ActionContext<Model>, volume: f64, date: String, choices: Vec<String>, active: bool) {
        // Echo exactly what the renderer sent, not the Rust defaults.
        ctx.update(|m| m.result = format!("{} {active} {volume:.0} {date}", choices.join(",")));
    }

    fn change_language(ctx: ActionContext<Model>) {
        // No model patch: only the formatting locale should invalidate the result.
        ctx.set_language_tag("de-DE");
    }

    fn opened(ctx: ActionContext<Model>) {
        // The Basic Catalog owns presentation and dismissal, not the controller.
        ctx.update(|m| m.result = "Opened".into());
    }
}

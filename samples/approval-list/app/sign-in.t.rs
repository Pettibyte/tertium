//! Public sign-in fixture. It does not contact a real identity service.

use crate::routes;
use tertium::{ActionContext, PageAccess};

struct SignIn;

#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    code: String,
    status: String,
}

#[tertium::page(access = PageAccess::Public, sign_in = true, model = Model)]
impl SignIn {
    /// Set the session flag before the router checks the requested destination again.
    async fn submit(ctx: ActionContext<Model, crate::App>, code: String) {
        if code.trim() == "demo" {
            ctx.app_mut(|app| app.signed_in = true);
            ctx.resume_after_sign_in(routes::Approvals);
        } else {
            ctx.update(|m| m.status = "That code did not match. Try demo.".into());
        }
    }
}

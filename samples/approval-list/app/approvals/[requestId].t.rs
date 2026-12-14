//! Protected detail for one sample approval. Only allowed routes run `load`.

use crate::{App, request_title, routes};
use tertium::{AccessDecision, ActionContext, PageAccess};

struct ApprovalDetail;

#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    request_id: String,
    title: String,
}

#[tertium::page(access = PageAccess::Authenticated, route = routes::ApprovalsDetail, model = Model)]
impl ApprovalDetail {
    /// Require sign-in before disclosing whether the request exists.
    fn access(app: &App, route: routes::ApprovalsDetail) -> AccessDecision {
        if !app.signed_in {
            return AccessDecision::SignInRequired;
        }
        match request_title(route.request_id.as_str()) {
            Some(_) => AccessDecision::Allow,
            None => AccessDecision::Forbidden,
        }
    }

    /// Access already confirmed the fixture ID.
    async fn load(ctx: ActionContext<Model, App>, route: routes::ApprovalsDetail) {
        let id = route.request_id.as_str();
        ctx.update(|m| {
            m.request_id = format!("Request ID: {id}");
            m.title = request_title(id).expect("allowed request").into();
        });
    }
}

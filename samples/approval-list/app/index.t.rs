//! Public landing page. The drawer and this page both open the shared list.

use crate::routes;
use tertium::{ActionContext, PageAccess};

struct Home;

#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {}

#[tertium::page(access = PageAccess::Public, model = Model)]
impl Home {
    /// Open the same route as the drawer entry.
    async fn open_list(ctx: ActionContext<Model, crate::App>) {
        ctx.navigate(routes::Approvals);
    }
}

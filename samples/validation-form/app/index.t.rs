//! Validate the submitted reference without changing the live input.
use tertium::{ActionContext, PageAccess, PageModel};

#[derive(Clone, Default, PartialEq, PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Form {
    reference: String,
    status: String,
}

struct ValidationForm;

#[tertium::page(access = PageAccess::Public, model = Form)]
impl ValidationForm {
    fn check_reference(ctx: ActionContext<Form>, reference: String) {
        // Only the status changes. The renderer keeps the input and selection.
        let message = if reference.trim().chars().count() < 3 {
            "Enter at least three characters."
        } else {
            "Code accepted."
        };
        ctx.update(|form| form.status = message.into());
    }
}

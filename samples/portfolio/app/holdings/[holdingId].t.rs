//! Full holding record addressed by the generated typed route.

use crate::{
    portfolio::{HOLDINGS, units_label, value_label},
    routes,
};
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App>;

#[derive(Default, Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    title: String,
    id: String,
    units: String,
    value: String,
    back: String,
}

struct HoldingDetail;

#[tertium::page(access = PageAccess::Public, route = routes::HoldingsDetail, model = Model)]
impl HoldingDetail {
    /// Use the session language, including on direct links to missing records.
    async fn load(ctx: Ctx, route: routes::HoldingsDetail) {
        let locale = ctx.app(|app| app.locale);
        ctx.set_language_tag(locale.tag());
        let holding = HOLDINGS.iter().find(|h| h.id == route.holding_id.as_str());
        ctx.update(|m| {
            m.back = locale
                .text("Back to portfolio", "Zurück zur Depotübersicht")
                .into();
            let Some(holding) = holding else {
                m.title = locale
                    .text("Holding not found.", "Position nicht gefunden.")
                    .into();
                return;
            };
            m.title = holding.name.into();
            m.id = format!(
                "{}: {}",
                locale.text("Holding ID", "Positions-ID"),
                holding.id
            );
            m.units = format!("{}: {}", units_label(locale), locale.number(holding.units));
            m.value = format!("{}: {}", value_label(locale), locale.usd(holding.cents));
        });
    }

    /// Return to a fresh portfolio in the same language.
    async fn back(ctx: Ctx) {
        ctx.navigate(routes::Index);
    }
}

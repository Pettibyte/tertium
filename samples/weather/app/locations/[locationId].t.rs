//! Location page: turn a route and progressive weather updates into localized cards.
//! The weather service owns all requests, retries and cache decisions.

use crate::{
    labels::{self, LocationLabels},
    routes,
    store::{Language, LocationId},
    time,
    weather::{Forecast, Observation, Period, Request, Status, Update, Weather},
};
use std::rc::Rc;
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App, Local>;

/// Keep the same report for retries without exposing it to the renderer.
#[derive(Default)]
struct Local {
    weather: Option<Rc<Weather>>,
}

/// One day or night in the forecast list.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct PeriodCard {
    icon: String,
    heading: String,
    text: String,
    detailed: String,
    wind: String,
}

/// The screen binds each section to its own content, message and retry button.
#[derive(Clone, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    labels: LocationLabels,
    header: String,
    show_main: bool,
    show_observation: bool,
    show_obs_icon: bool,
    obs_icon: String,
    show_obs_text: bool,
    obs_text: String,
    show_obs_moisture: bool,
    obs_moisture: String,
    show_obs_wind: bool,
    obs_wind: String,
    obs_detail: String,
    obs_status: String,
    show_obs_retry: bool,
    periods: Vec<PeriodCard>,
    forecast_status: String,
    show_forecast_retry: bool,
    show_error: bool,
    error_message: String,
}

struct LocationDetail;

#[tertium::page(
    access = PageAccess::Public,
    route = routes::LocationsDetail,
    model = Model,
    local = Local
)]
impl LocationDetail {
    /// Resolve picker selections and deep links identically. Invalid links never request weather.
    async fn load(ctx: Ctx, route: routes::LocationsDetail) {
        let language = ctx.app(|app| app.language);
        ctx.set_language_tag(language.code());
        ctx.update(|m| m.labels = labels::location(language));
        let Some(id) = LocationId::parse(route.location_id.as_str()) else {
            ctx.update(|m| m.error(m.labels.invalid.clone()));
            return;
        };

        let storage = ctx.system().storage();
        let (header, destination) = ctx.app(|app| app.location(id, storage));
        ctx.update(|m| {
            m.header = header;
            m.show_main = true;
        });
        let weather = Rc::new(Weather::open(id, destination).await);
        ctx.local_mut(|local| local.weather = Some(weather));
        request(&ctx, Request::Open).await;
    }

    /// Only an active retry button can start a new request for this section.
    async fn retry_observation(ctx: Ctx) {
        if ctx.read(|m| m.show_obs_retry) {
            request(&ctx, Request::RetryObservation).await;
        }
    }

    /// Keep the observation visible while the forecast retries.
    async fn retry_forecast(ctx: Ctx) {
        if ctx.read(|m| m.show_forecast_retry) {
            request(&ctx, Request::RetryForecast).await;
        }
    }

    /// Return to the picker from an invalid or uncovered location.
    async fn go_home(ctx: Ctx) {
        ctx.navigate(routes::Index);
    }
}

/// Apply each section as it arrives, without borrowing page state across an await.
async fn request(ctx: &Ctx, request: Request) {
    let Some(weather) = ctx.local(|local| local.weather.clone()) else {
        return;
    };
    let language = ctx.app(|app| app.language);
    weather
        .request(request, |update| ctx.update(|m| m.apply(update, language)))
        .await;
}

impl Model {
    /// Replace the cards with an explanation and a route back to Home.
    fn error(&mut self, message: String) {
        self.show_main = false;
        self.show_error = true;
        self.error_message = message;
    }

    /// Change only the section named by the service update.
    fn apply(&mut self, update: Update, language: Language) {
        let labels = &self.labels;
        match update {
            Update::NoCoverage => self.error(labels.no_coverage.clone()),
            Update::Observation(data, status) => {
                self.show_observation = data.is_some();
                if let Some(observation) = data {
                    self.obs_text = observation_text(&observation, language);
                    self.obs_moisture = observation_moisture(&observation, labels);
                    self.obs_wind = observation_wind(&observation, labels, language);
                    self.obs_detail = observation_detail(&observation, labels);
                    self.obs_icon = observation.icon;
                    // Stations can omit any of these fields independently.
                    self.show_obs_icon = !self.obs_icon.trim().is_empty();
                    self.show_obs_text = !self.obs_text.is_empty();
                    self.show_obs_moisture = !self.obs_moisture.is_empty();
                    self.show_obs_wind = !self.obs_wind.is_empty();
                }
                self.show_obs_retry = matches!(status, Status::Failed(_));
                self.obs_status = message(
                    status,
                    labels,
                    &labels.obs_loading,
                    &labels.obs_unavailable,
                    &labels.obs_failed,
                );
            }
            Update::Forecast(data, status) => {
                self.periods = data
                    .map(|forecast| cards(forecast, labels, language))
                    .unwrap_or_default();
                self.show_forecast_retry = matches!(status, Status::Failed(_));
                self.forecast_status = message(
                    status,
                    labels,
                    &labels.fc_loading,
                    &labels.fc_unavailable,
                    &labels.fc_failed,
                );
            }
        }
    }
}

/// Keep the last update time visible during a refresh and after a failure.
fn message(
    status: Status,
    labels: &LocationLabels,
    loading: &str,
    unavailable: &str,
    failed: &str,
) -> String {
    match status {
        Status::Ready => String::new(),
        Status::Unavailable => unavailable.to_owned(),
        Status::Loading(None) => loading.to_owned(),
        Status::Failed(None) => failed.to_owned(),
        Status::Loading(Some(at)) | Status::Failed(Some(at)) => {
            let detail = if matches!(status, Status::Failed(_)) {
                &labels.refresh_failed
            } else {
                loading
            };
            format!(
                "{} {} UTC. {detail}",
                labels.updated,
                time::format_utc_hhmm(at)
            )
        }
    }
}

/// Show at most one decimal place for temperatures and wind speed.
fn measurement(value: f64) -> String {
    if value.fract() == 0.0 {
        format!("{value:.0}")
    } else {
        format!("{value:.1}")
    }
}

/// Omit unavailable measurements rather than displaying zero.
fn observation_text(observation: &Observation, language: Language) -> String {
    let mut parts = Vec::new();
    if let Some(temperature) = observation.temperature {
        parts.push(format!("{} °F", measurement(temperature.fahrenheit())));
    }
    let description = observation.text_description.trim();
    if !description.is_empty() {
        parts.push(labels::condition(description, language));
    }
    parts.join(" · ")
}

/// Join just the measurements the station supplied, without a dangling separator.
fn observation_moisture(observation: &Observation, labels: &LocationLabels) -> String {
    let mut parts = Vec::new();
    if let Some(humidity) = observation.humidity_percent {
        parts.push(format!("{} {humidity:.0}%", labels.humidity));
    }
    if let Some(dew_point) = observation.dew_point {
        parts.push(format!(
            "{} {} °F",
            labels.dew_point,
            measurement(dew_point.fahrenheit())
        ));
    }
    parts.join(" · ")
}

/// Show either wind measurement independently. Calm winds have no meaningful direction.
fn observation_wind(
    observation: &Observation,
    labels: &LocationLabels,
    language: Language,
) -> String {
    let mut parts = Vec::new();
    if let Some(bearing) = observation
        .wind_degrees
        .filter(|_| observation.wind_mph != Some(0.0))
    {
        parts.push(labels::wind_bearing(bearing, language));
    }
    if let Some(speed) = observation.wind_mph {
        parts.push(format!("{} mph", measurement(speed)));
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("{} {}", labels.wind, parts.join(" "))
    }
}

/// Always identify the station, even if its timestamp is missing.
fn observation_detail(observation: &Observation, labels: &LocationLabels) -> String {
    let station = match &observation.station_name {
        Some(name) => format!("{} ({})", name.trim(), observation.station),
        None => format!("{} {}", labels.station, observation.station),
    };
    match time::Timestamp::parse(&observation.timestamp) {
        Some(timestamp) => format!(
            "{station} · {} {}",
            labels.observed,
            time::format_observed(&timestamp)
        ),
        None => station,
    }
}

/// Use the forecast location's offset, not the device's, to determine today.
fn cards(forecast: Forecast, labels: &LocationLabels, language: Language) -> Vec<PeriodCard> {
    let today = forecast
        .periods
        .first()
        .and_then(|period| time::Timestamp::parse(&period.start_time))
        .map(|start| time::civil_at(time::now_epoch(), start.offset_minutes));
    forecast
        .periods
        .into_iter()
        .map(|period| period_card(period, labels, language, today))
        .collect()
}

/// Use the supplied heading if the period has no usable local timestamp.
fn period_card(
    period: Period,
    labels: &LocationLabels,
    language: Language,
    today: Option<(i32, u32, u32)>,
) -> PeriodCard {
    let heading = time::Timestamp::parse(&period.start_time)
        .and_then(|start| today.and_then(|today| time::heading(&start, period.is_daytime, today)))
        .map(|heading| labels.heading(heading))
        .unwrap_or(period.name);
    PeriodCard {
        icon: period.icon,
        heading,
        text: format!(
            "{} °{} · {}",
            measurement(period.temperature),
            period.temperature_unit,
            labels::condition(&period.short_forecast, language)
        ),
        detailed: period.detailed_forecast,
        wind: format!(
            "{} {} {}",
            labels.wind,
            labels::wind_direction(&period.wind_direction, language),
            period.wind_speed
        ),
    }
}

#[cfg(test)]
#[path = "location.tests.rs"]
mod tests;

//! Load one weather report and publish each section as it becomes available.
//! This service owns NWS request ordering and cache policy, not page state or labels.

use crate::{
    cache::{CachedReport, Section},
    nws::{self, Fresh, NwsApi, NwsError},
    store::{LocationId, report_key},
    time,
};
use futures::lock::Mutex;
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use tertium::Storage;

#[cfg(test)]
#[path = "weather.tests.rs"]
mod tests;

// The cards use these values directly. No transport or cache types cross the page boundary.
pub use crate::nws::{Forecast, Observation, Period};

/// Session-only reports for links that are not in the saved list.
#[derive(Clone, Default)]
pub struct SessionReports(Rc<RefCell<BTreeMap<String, CachedReport>>>);

impl SessionReports {
    /// Clear session reports and try every saved location. An unreadable list is not an empty list.
    pub async fn clear(&self, storage: &Storage, saved: Option<Vec<LocationId>>) -> bool {
        self.0.borrow_mut().clear();
        let Some(ids) = saved else { return false };
        let mut cleared = true;
        for id in ids {
            // One failed removal must not prevent cleanup of the remaining reports.
            if storage.remove(&report_key(&id)).await.is_err() {
                cleared = false;
            }
        }
        cleared
    }
}

/// Where a report lives between visits.
pub enum Destination {
    /// A saved location survives a restart.
    Saved(Storage),
    /// An unsaved link never writes to device storage.
    Unsaved(SessionReports),
}

/// The scope of a user request. A retry never supersedes the other section.
#[derive(Clone, Copy, PartialEq)]
pub enum Request {
    /// Show cached values and fetch only missing or expired sections.
    Open,
    /// Retry only the station measurement.
    RetryObservation,
    /// Retry only the day/night forecast.
    RetryForecast,
}

/// The state of a single section. Times refer to the last successful retrieval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// The data is current.
    Ready,
    /// A request is in progress, possibly with older data still visible.
    Loading(Option<i64>),
    /// The provider has no data for this section.
    Unavailable,
    /// The request failed. Keep any previous data and offer a retry.
    Failed(Option<i64>),
}

/// An independent change to a report. A failure in one section leaves the other intact.
pub enum Update {
    /// Current conditions at the first nearby station.
    Observation(Option<Observation>, Status),
    /// Forecast periods in provider order.
    Forecast(Option<Forecast>, Status),
    /// The coordinates are outside the provider's coverage.
    NoCoverage,
}

/// A report shared by the initial load and section retries for one location.
pub struct Weather {
    id: LocationId,
    destination: Destination,
    report: Mutex<CachedReport>,
}

impl Weather {
    /// Read the previous report. Missing or corrupt entries behave like a first visit.
    pub async fn open(id: LocationId, destination: Destination) -> Self {
        let mut report = match &destination {
            Destination::Saved(storage) => storage
                .get::<CachedReport>(&report_key(&id))
                .await
                .ok()
                .flatten(),
            Destination::Unsaved(reports) => reports.0.borrow().get(&id.as_segment()).cloned(),
        }
        .unwrap_or_default();
        // Never show an ended period from a previous visit as upcoming weather.
        let now = time::now_epoch();
        if let Some(section) = &mut report.forecast {
            section.data.periods.retain(|period| {
                time::Timestamp::parse(&period.end_time).is_none_or(|end| end.epoch() > now)
            });
        }
        Self {
            id,
            destination,
            report: Mutex::new(report),
        }
    }

    /// Publish cached values immediately, then publish each network result independently.
    pub async fn request(&self, request: Request, publish: impl Fn(Update)) {
        self.fetch(&nws::source(), request, publish).await;
    }

    /// Resolve missing links once, then run the two independent requests concurrently.
    async fn fetch(&self, api: &impl NwsApi, request: Request, publish: impl Fn(Update)) {
        let mut report = self.report.lock().await;
        let now = time::now_epoch();
        let (observation, forecast) = match request {
            Request::Open => (
                report.section_expired(&report.observation, now),
                report.section_expired(&report.forecast, now),
            ),
            Request::RetryObservation => (true, false),
            Request::RetryForecast => (false, true),
        };
        if request != Request::RetryForecast {
            publish(initial(
                &report.observation,
                observation,
                Update::Observation,
            ));
        }
        if request != Request::RetryObservation {
            publish(initial(&report.forecast, forecast, Update::Forecast));
        }
        if !observation && !forecast {
            return;
        }

        // A points lookup supplies both links. Only a 404 here means no coverage.
        if (observation && report.stations_url.is_none())
            || (forecast && report.forecast_url.is_none())
        {
            match api.points(self.id.latitude(), self.id.longitude()).await {
                Ok(points) => {
                    report.time_zone = points.time_zone;
                    report.stations_url = points.observation_stations;
                    report.forecast_url = points.forecast;
                }
                Err(NwsError::NotFound) => {
                    publish(Update::NoCoverage);
                    return;
                }
                Err(error) => {
                    if observation {
                        publish(complete(
                            &mut report.observation,
                            Err(error),
                            Update::Observation,
                        ));
                    }
                    if forecast {
                        publish(complete(&mut report.forecast, Err(error), Update::Forecast));
                    }
                    return;
                }
            }
        }
        let stations_url = report.stations_url.clone();
        let forecast_url = report.forecast_url.clone();
        // Release the report before either section starts. A retry can run while its sibling waits.
        drop(report);
        futures::join!(
            async {
                if observation {
                    let result = observe(api, stations_url.as_deref()).await;
                    let mut report = self.report.lock().await;
                    publish(complete(
                        &mut report.observation,
                        result,
                        Update::Observation,
                    ));
                }
            },
            async {
                if forecast {
                    let result = match forecast_url {
                        Some(url) => api.forecast(&url).await.map(Some),
                        None => Ok(None),
                    };
                    let mut report = self.report.lock().await;
                    publish(complete(&mut report.forecast, result, Update::Forecast));
                }
            }
        );

        // Serialize writes of the merged report so a late sibling cannot overwrite a retry.
        // Storage failure must not hide a report already published to the caller.
        let report = self.report.lock().await;
        match &self.destination {
            Destination::Saved(storage) => {
                let _ = storage.set(&report_key(&self.id), &*report).await;
            }
            Destination::Unsaved(reports) => {
                reports
                    .0
                    .borrow_mut()
                    .insert(self.id.as_segment(), report.clone());
            }
        }
    }
}

/// A missing link or an empty station list is different from a failed request.
async fn observe(
    api: &impl NwsApi,
    url: Option<&str>,
) -> Result<Option<Fresh<Observation>>, NwsError> {
    let Some(url) = url else { return Ok(None) };
    let stations = api.stations(url).await?;
    match stations.first() {
        Some(id) => api.latest(id).await.map(Some),
        None => Ok(None),
    }
}

/// Describe the previous value while a refresh is pending, or reuse it as current.
fn initial<T: Clone>(
    section: &Option<Section<T>>,
    loading: bool,
    update: fn(Option<T>, Status) -> Update,
) -> Update {
    let status = if loading {
        Status::Loading(section.as_ref().map(|s| s.fetched_at))
    } else {
        Status::Ready
    };
    update(section.as_ref().map(|s| s.data.clone()), status)
}

/// Replace only the completed section. A transient failure preserves its previous value.
fn complete<T: Clone>(
    section: &mut Option<Section<T>>,
    result: Result<Option<Fresh<T>>, NwsError>,
    update: fn(Option<T>, Status) -> Update,
) -> Update {
    let status = match result {
        Ok(Some(fresh)) => {
            *section = Some(Section {
                fetched_at: time::now_epoch(),
                expires_at: fresh.expires_at,
                data: fresh.data,
            });
            Status::Ready
        }
        Ok(None) => {
            *section = None;
            Status::Unavailable
        }
        Err(_) => Status::Failed(section.as_ref().map(|s| s.fetched_at)),
    };
    update(section.as_ref().map(|s| s.data.clone()), status)
}

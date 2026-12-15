//! Exercise progressive updates and overlapping retries without a page, clock delays or HTTP.

use super::*;
use crate::nws::Points;
use futures::{channel::oneshot, executor::block_on};
use std::cell::Cell;

/// Fail the first station request and hold the forecast until the test releases it.
struct DelayedForecast {
    fail_stations: Cell<bool>,
    release: Cell<Option<oneshot::Receiver<()>>>,
}

impl NwsApi for DelayedForecast {
    /// The first visit resolves both links; retries must reuse them.
    async fn points(&self, _: f64, _: f64) -> Result<Points, NwsError> {
        Ok(Points {
            forecast: Some("forecast".into()),
            observation_stations: Some("stations".into()),
            time_zone: "UTC".into(),
        })
    }

    /// A second forecast request would consume the same receiver twice and fail the test.
    async fn forecast(&self, _: &str) -> Result<Fresh<Forecast>, NwsError> {
        self.release.take().unwrap().await.unwrap();
        Ok(Fresh {
            data: Forecast { periods: vec![] },
            expires_at: None,
        })
    }

    /// The retry can reach the station even when the forecast is pending.
    async fn stations(&self, _: &str) -> Result<Vec<String>, NwsError> {
        if self.fail_stations.replace(false) {
            Err(NwsError::Unavailable)
        } else {
            Ok(vec!["KSEA".into()])
        }
    }

    /// Return a distinct station measurement for the retry.
    async fn latest(&self, station: &str) -> Result<Fresh<Observation>, NwsError> {
        Ok(Fresh {
            data: Observation {
                station: station.into(),
                text_description: "Clear".into(),
                ..Observation::default()
            },
            expires_at: None,
        })
    }
}

#[test]
fn retry_preserves_pending_forecast_and_merges_both_results() {
    // Drive the futures explicitly so the order does not depend on thread scheduling.
    block_on(async {
        let (release, wait) = oneshot::channel();
        let api = DelayedForecast {
            fail_stations: Cell::new(true),
            release: Cell::new(Some(wait)),
        };
        let id = LocationId::parse("476062_-1223321").unwrap();
        let session = SessionReports::default();
        let weather = Weather::open(id, Destination::Unsaved(session.clone())).await;
        let updates = RefCell::new(Vec::new());
        let publish = |update| updates.borrow_mut().push(update);
        let mut open = Box::pin(weather.fetch(&api, Request::Open, publish));
        assert!(futures::poll!(&mut open).is_pending());
        assert!(matches!(
            updates.take().as_slice(),
            [
                Update::Observation(None, Status::Loading(None)),
                Update::Forecast(None, Status::Loading(None)),
                Update::Observation(None, Status::Failed(None)),
            ]
        ));

        let mut retry = Box::pin(weather.fetch(&api, Request::RetryObservation, publish));
        assert!(futures::poll!(&mut retry).is_ready());
        assert!(matches!(
            updates.take().as_slice(),
            [
                Update::Observation(None, Status::Loading(None)),
                Update::Observation(Some(_), Status::Ready),
            ]
        ));
        release.send(()).unwrap();
        open.await;
        assert!(matches!(
            updates.take().as_slice(),
            [Update::Forecast(Some(_), Status::Ready)]
        ));

        // A subsequent visit sees both results, even if the next station refresh fails.
        let reopened = Weather::open(id, Destination::Unsaved(session)).await;
        api.fail_stations.set(true);
        reopened
            .fetch(&api, Request::RetryObservation, publish)
            .await;
        assert!(matches!(updates.take().as_slice(), [
            Update::Observation(Some(_), Status::Loading(Some(at))),
            Update::Observation(Some(_), Status::Failed(Some(previous))),
        ] if at == previous));
        let report = reopened.report.lock().await;
        assert!(report.observation.is_some() && report.forecast.is_some());
    });
}

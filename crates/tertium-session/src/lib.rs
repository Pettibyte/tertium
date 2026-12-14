//! One owner-thread session per app instance. Both native and Web bridges use
//! the same event decoder and ordered A2UI batches. Hosts only schedule wakes.

mod page;
mod requests;
mod route;
mod routing;
mod wake;

pub use page::{Batch, Event, Lifecycle};
pub use requests::{DrawerLabels, ThemeMode};
pub use requests::{
    HostValue, Outcome, PageContext, Request, RequestError, RequestKind, RequestTag,
};
pub use route::{Route, RouteTable};
pub use routing::{
    AccessDecision, History, Mount, NavigationMode, RouteSpec, RouteState, StartupHook,
};

use page::Page;
use routing::Routing;
use std::{
    error::Error,
    fmt,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
};
use wake::Scheduler;

static LAST_SESSION: AtomicU32 = AtomicU32::new(0);

/// A rejected input leaves the sequence unchanged. A fatal error ends the session.
#[derive(Debug, PartialEq, Eq)]
pub enum SessionError {
    /// The host used a closed session.
    Closed,
    /// The input did not match the event schema.
    InvalidEvent,
    /// The action named another surface.
    WrongSurface,
    /// The page has no such handler.
    UnknownAction,
    /// The action came from another component.
    WrongSource,
    /// The payload failed the generated decoder.
    InvalidContext,
    /// A factory registered the same handler twice.
    DuplicateAction,
    /// The page cannot serialize its initial model.
    InvalidSeed,
    /// The page cannot publish its changes.
    InvalidPatch,
    /// The page is absent, stale, or not attached.
    WrongPage,
    /// The outcome does not match the pending operation.
    WrongRequest,
    /// A session counter cannot advance.
    Capacity,
    /// No more tasks fit in this page.
    Busy,
    /// The host supplied an invalid destination.
    InvalidRoute,
    /// A generated route or factory failed after dispatch began.
    Configuration,
}

impl SessionError {
    /// Give both bridges the same opt-in diagnostic without exposing event data.
    #[doc(hidden)]
    pub fn report(&self, session_id: Option<u32>, emit: impl FnOnce(&str)) {
        // The iOS and Web tools both compile optimized Rust during development.
        if option_env!("TERTIUM_SESSION_DIAGNOSTICS") == Some("1") {
            emit(&self.diagnostic(session_id));
        }
    }

    fn diagnostic(&self, session_id: Option<u32>) -> String {
        // SessionError variants are fieldless. Never include raw input or model values.
        match session_id {
            None => format!("[Tertium] Session open failed: {self:?}"),
            Some(id) if self.is_fatal() => {
                format!("[Tertium] Session {id}: fatal {self:?} — session stopped")
            }
            Some(id) => format!("[Tertium] Session {id}: rejected {self:?}"),
        }
    }

    /// Fatal errors require a new session, never a replay.
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            Self::Closed
                | Self::DuplicateAction
                | Self::InvalidSeed
                | Self::InvalidPatch
                | Self::Capacity
                | Self::Configuration
        )
    }
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Diagnostics never include payloads or stored values.
        f.write_str(match self {
            Self::Closed => "Tertium app session is closed",
            Self::InvalidEvent => "Invalid session event",
            Self::WrongSurface => "Action targets another surface",
            Self::UnknownAction => "Unknown action",
            Self::WrongSource => "Unexpected action source component",
            Self::InvalidContext => "Invalid action context",
            Self::DuplicateAction => "Duplicate action registration",
            Self::InvalidSeed => "Invalid initial page model",
            Self::InvalidPatch => "Invalid page model update",
            Self::WrongPage => "Event targets an inactive page",
            Self::WrongRequest => "Result does not match a pending request",
            Self::Capacity => "Session counter exhausted",
            Self::Busy => "Page task limit reached",
            Self::InvalidRoute => "Invalid route",
            Self::Configuration => "Invalid session configuration",
        })
    }
}
impl Error for SessionError {}

#[test]
fn reports_only_the_session_outcome_and_error_kind() {
    // Both build modes use the same formatting and differ only in delivery.
    for (error, id, expected) in [
        (
            SessionError::WrongPage,
            Some(7),
            "[Tertium] Session 7: rejected WrongPage",
        ),
        (
            SessionError::InvalidPatch,
            Some(7),
            "[Tertium] Session 7: fatal InvalidPatch — session stopped",
        ),
        (
            SessionError::Configuration,
            None,
            "[Tertium] Session open failed: Configuration",
        ),
    ] {
        assert_eq!(error.diagnostic(id), expected);
        let mut message = None;
        error.report(id, |text| message = Some(text.to_owned()));
        assert_eq!(
            message.as_deref(),
            (option_env!("TERTIUM_SESSION_DIAGNOSTICS") == Some("1")).then_some(expected)
        );
    }
}

/// Local runtime. The generated route and lifecycle closures own the app state.
pub struct TertiumAppSession {
    id: u32,
    sequence: u32,
    closed: bool,
    configuring: bool,
    foreground: Option<bool>,
    initializer: Option<page::Initializer>,
    lifecycle: Option<Box<dyn Fn(Lifecycle)>>,
    scheduler: Arc<Scheduler>,
    routing: Routing,
    page: Page,
}

impl TertiumAppSession {
    /// Open without starting a page. `wake` must post a deferred notification,
    /// not call back into this session. The host unregisters it on close.
    pub fn open_routed(
        routes: Vec<RouteSpec>,
        saved: Option<StartupHook>,
        lifecycle: Option<Box<dyn Fn(Lifecycle)>>,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, SessionError> {
        let routing = Routing::new(routes, saved)?;
        // Reserve zero for invalid host handles. Never wrap into a live ID.
        #[allow(deprecated)]
        let previous = LAST_SESSION
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| SessionError::Capacity)?;
        Ok(Self {
            id: previous + 1,
            sequence: 0,
            closed: false,
            configuring: false,
            foreground: None,
            initializer: None,
            lifecycle,
            scheduler: Scheduler::new(wake),
            routing,
            page: Page::new(0, 0),
        })
    }

    /// Install the one-time async initializer on a newly opened session.
    pub fn with_initializer<F, Fut>(mut self, initialize: F) -> Self
    where
        F: FnOnce(PageContext) -> Fut + 'static,
        Fut: Future<Output = ()> + 'static,
    {
        // Initialization and saved-route selection share page zero's storage mailbox.
        assert!(!self.closed && self.foreground.is_none() && self.initializer.is_none());
        self.initializer = Some(Box::new(move |ctx| Box::pin(initialize(ctx))));
        self
    }

    /// Identify this instance in host requests and responses.
    pub fn session_id(&self) -> u32 {
        self.id
    }

    /// Allow a host to assign an ID unique across document loads before startup.
    pub fn set_session_id(&mut self, id: u32) -> Result<(), SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        if self.configuring || self.sequence != 0 || id == 0 {
            return Err(SessionError::InvalidEvent);
        }
        self.id = id;
        Ok(())
    }

    /// Decode one event and return exactly one structured batch on success.
    pub fn dispatch_json(&mut self, input: &str) -> Result<String, SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        let event = serde_json::from_str(input).map_err(|_| SessionError::InvalidEvent)?;
        let batch = self.dispatch_event(event)?;
        serde_json::to_string(&batch).map_err(|_| {
            self.close();
            SessionError::InvalidPatch
        })
    }

    /// Stop scheduling before cancelling tasks and releasing captured state.
    pub fn close(&mut self) {
        if !self.closed {
            self.closed = true;
            self.scheduler.close();
            self.page.invalidate();
            self.routing = Routing::default();
            self.initializer = None;
            self.lifecycle = None;
        }
    }
}

impl Drop for TertiumAppSession {
    fn drop(&mut self) {
        // Dropping a live session has the same cancellation order as close.
        self.close();
    }
}

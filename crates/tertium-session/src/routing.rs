//! Resolve history, access and page identity together. Only an allowed route
//! carries a factory into the commit step. The host never acknowledges history.

use crate::{PageContext, Route, SessionError, TertiumAppSession, route::match_path};
use serde::{Deserialize, Serialize};
use std::{cell::Cell, future::Future, pin::Pin, rc::Rc};

/// Application policy for one attempted route entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessDecision {
    /// Enter the requested page.
    Allow,
    /// Remember the destination and open the sign-in page.
    SignInRequired,
    /// Do not instantiate the requested page.
    Forbidden,
}

/// How the host applies the resolved path.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NavigationMode {
    /// Add an entry.
    Push,
    /// Change the current entry.
    Replace,
    /// Reflect an existing entry without adding another.
    Traverse,
}

/// A history operation to apply before mounting the view.
#[derive(Debug, Serialize)]
pub struct History {
    /// Local path, even when it starts with `//`.
    pub path: String,
    /// Apply this operation once.
    pub mode: NavigationMode,
}

/// Which view the host must install.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RouteState {
    /// The batch includes a document and initial model.
    Page,
    /// No route matched the path.
    NotFound,
    /// The policy denied access.
    Forbidden,
}

/// Only page mounts disclose a surface, pattern or page ID.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mount {
    /// Page or shell view.
    pub state: RouteState,
    /// Identity for attachment, actions and results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_instance_id: Option<u32>,
    /// Generated route pattern, also used by Web preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<&'static str>,
    /// Surface named by the initial document.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_id: Option<&'static str>,
}

type Access = Box<dyn Fn(&Route) -> Result<AccessDecision, SessionError>>;
type Factory = Box<dyn Fn(&mut TertiumAppSession, &Route) -> Result<(), SessionError>>;

/// Generated route closures capture the same session-local application state.
pub struct RouteSpec {
    /// Checked route pattern.
    pub pattern: &'static str,
    /// Whether this is the unique sign-in destination.
    pub sign_in: bool,
    /// Read-only policy adapter.
    pub access: Access,
    /// Surface named by the document.
    pub surface_id: &'static str,
    /// Checked A2UI createSurface document without a data model.
    pub surface_json: &'static str,
    /// Install fresh typed state and handlers for this entry.
    pub configure: Factory,
}

/// Resolve a saved location if the host did not supply one.
pub type StartupHook = Box<dyn Fn(PageContext) -> Pin<Box<dyn Future<Output = Option<Route>>>>>;

type Saved = Rc<Cell<Option<Option<Route>>>>;

pub(super) enum Intent {
    Navigate(Route, NavigationMode),
    Resume(Route),
}

#[derive(Default)]
pub(super) struct Routing {
    routes: Vec<Rc<RouteSpec>>,
    startup: Option<StartupHook>,
    // Page zero must finish initialization before any route's access check runs.
    pub(super) initializing: Option<Option<String>>,
    resolving: Option<Saved>,
    on_sign_in: bool,
    resume: Option<Route>,
}

pub(super) struct Entry {
    pub history: History,
    pub state: RouteState,
    pub page: Option<(Rc<RouteSpec>, Route)>,
}

impl Routing {
    /// Validate the generated table before exposing a session to the host.
    pub(super) fn new(
        routes: Vec<RouteSpec>,
        startup: Option<StartupHook>,
    ) -> Result<Self, SessionError> {
        let mut sign_in = false;
        for (index, spec) in routes.iter().enumerate() {
            if routes[..index]
                .iter()
                .any(|other| other.pattern == spec.pattern)
            {
                return Err(SessionError::InvalidRoute);
            }
            if spec.sign_in {
                if sign_in || Route::new(spec.pattern, []).path().is_none() {
                    return Err(SessionError::InvalidRoute);
                }
                sign_in = true;
            }
        }
        Ok(Self {
            routes: routes.into_iter().map(Rc::new).collect(),
            startup,
            ..Self::default()
        })
    }

    /// A saved route may become invalid after the app changes its route table.
    fn checked_path(&self, route: &Route) -> Option<String> {
        route
            .path()
            .filter(|path| self.find(path).as_ref() == Some(route))
    }

    /// Use the same matching rules as generated destination helpers.
    fn find(&self, path: &str) -> Option<Route> {
        match_path(self.routes.iter().map(|spec| spec.pattern), path)
    }

    /// A fresh access decision is mandatory, including on resume.
    fn check(
        &mut self,
        route: Route,
        path: String,
        mode: NavigationMode,
        resuming: bool,
    ) -> Result<Option<Entry>, SessionError> {
        let spec = self
            .routes
            .iter()
            .find(|s| s.pattern == route.pattern())
            .ok_or(SessionError::Configuration)?;
        let mut history = History { path, mode };
        let page = match (spec.access)(&route).map_err(|_| SessionError::Configuration)? {
            AccessDecision::Allow => Some((spec.clone(), route)),
            AccessDecision::Forbidden => None,
            AccessDecision::SignInRequired => {
                if resuming {
                    // Keep the existing sign-in page and destination for another attempt.
                    return Ok(None);
                }
                let login = self
                    .routes
                    .iter()
                    .find(|s| s.sign_in)
                    .ok_or(SessionError::Configuration)?;
                let destination = Route::new(login.pattern, []);
                if spec.sign_in || (login.access)(&destination).ok() != Some(AccessDecision::Allow)
                {
                    return Err(SessionError::Configuration);
                }
                self.resume = Some(route);
                history.path = login.pattern.into();
                if mode == NavigationMode::Traverse {
                    history.mode = NavigationMode::Replace;
                }
                Some((login.clone(), destination))
            }
        };
        let state = if page.is_some() {
            RouteState::Page
        } else {
            RouteState::Forbidden
        };
        Ok(Some(Entry {
            history,
            state,
            page,
        }))
    }

    /// Validate before accepting a deferred link, not on an unrelated response turn.
    pub(super) fn validate_path(path: &str) -> Result<(), SessionError> {
        if !path.starts_with('/') || path.contains('\\') || path.chars().any(char::is_control) {
            return Err(SessionError::InvalidRoute);
        }
        Ok(())
    }

    /// A malformed URL is rejected; a well-formed unknown path mounts the shell.
    pub(super) fn url(
        &mut self,
        path: String,
        mode: NavigationMode,
    ) -> Result<Option<Entry>, SessionError> {
        Self::validate_path(&path)?;
        match self.find(&path) {
            Some(route) => self.check(route, path, mode, false),
            None => Ok(Some(Entry {
                history: History { path, mode },
                state: RouteState::NotFound,
                page: None,
            })),
        }
    }

    /// A committed link supersedes saved-route work and any abandoned login.
    pub(super) fn commit(&mut self, entry: &Entry) {
        self.resolving = None;
        self.startup = None;
        self.on_sign_in = entry.page.as_ref().is_some_and(|(spec, _)| spec.sign_in);
        if !self.on_sign_in {
            self.resume = None;
        }
    }

    /// Resolve navigation only after the bounded task pass ends.
    pub(super) fn finish(&mut self, intent: Option<Intent>) -> Result<Option<Entry>, SessionError> {
        let (route, mode, resuming) = match intent {
            Some(Intent::Navigate(route, mode)) => (route, mode, false),
            Some(Intent::Resume(fallback)) if self.on_sign_in => (
                self.resume.clone().unwrap_or(fallback),
                NavigationMode::Replace,
                true,
            ),
            Some(Intent::Resume(_)) => return Err(SessionError::Configuration),
            None => {
                let Some(saved) = self.resolving.as_ref().and_then(|result| result.take()) else {
                    return Ok(None);
                };
                if let Some(route) = saved
                    && let Some(path) = self.checked_path(&route)
                {
                    return self.check(route, path, NavigationMode::Replace, false);
                }
                return self.url("/".into(), NavigationMode::Replace);
            }
        };
        let path = self
            .checked_path(&route)
            .ok_or(SessionError::Configuration)?;
        self.check(route, path, mode, resuming)
    }
}

impl TertiumAppSession {
    /// Prefer an explicit link. Only a missing path may start a saved-route task.
    pub(super) fn startup(&mut self, path: Option<String>) -> Result<Option<Entry>, SessionError> {
        if let Some(path) = path {
            return self.routing.url(path, NavigationMode::Replace);
        }
        let Some(start) = self.routing.startup.take() else {
            return self.routing.url("/".into(), NavigationMode::Replace);
        };
        let result = Rc::new(Cell::new(None));
        self.routing.resolving = Some(result.clone());
        let context = self.page.context.clone();
        self.page.tasks.push(Box::pin(async move {
            result.set(Some(start(context).await));
        }));
        Ok(None)
    }
}

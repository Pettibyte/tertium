//! Run a single local turn. Generated closures own the typed model. Only the
//! initial document, changed fields and action payloads cross the JSON boundary.

use crate::{
    History, Mount, NavigationMode, Outcome, PageContext, Request, RequestTag, SessionError,
    TertiumAppSession, routing::Entry,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    task::{Context, Waker},
};

pub(super) const LIMIT: usize = 64;
type Task = Pin<Box<dyn Future<Output = ()>>>;
pub(super) type Initializer = Box<dyn FnOnce(PageContext) -> Task>;
type Hook = Box<dyn Fn(PageContext) -> Task>;
type Start = Box<dyn Fn(PageContext, Value) -> Result<Task, SessionError>>;
type Changes = Vec<(String, Value)>;

/// A change from the startup baseline, not a view attachment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    /// The application became active.
    Foregrounded,
    /// The application became inactive.
    Backgrounded,
}

/// The complete set of owner-thread inputs. Unknown fields are rejected.
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Event {
    /// Start once, optionally resolving a saved route.
    Startup {
        path: Option<String>,
        foreground: bool,
    },
    /// Dispatch a link or history traversal.
    Navigate { path: String, mode: NavigationMode },
    /// Start load once the host has applied the initial model.
    Attached { page_instance_id: u32 },
    /// Invoke a checked component action.
    Action {
        page_instance_id: u32,
        name: String,
        surface_id: String,
        source_component_id: String,
        context: Value,
    },
    /// Report a platform lifecycle signal.
    Lifecycle { foreground: bool },
    /// Complete a typed platform operation.
    Result {
        session_id: u32,
        page_instance_id: u32,
        request_id: u32,
        request_kind: RequestTag,
        outcome: Outcome,
    },
    /// Deliver a deferred owner-thread notification.
    #[serde(deserialize_with = "empty_payload")]
    Wake,
}

/// Serde ignores extra fields for internally tagged unit variants by default.
pub(super) fn empty_payload<'de, D: serde::Deserializer<'de>>(input: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(input).map(|_| ())
}

/// One ordered host transaction, including turns with no effects.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    /// Session that produced this response.
    pub session_id: u32,
    /// Consecutive positive number, never a replay cursor.
    pub sequence: u32,
    /// Apply history before mounting.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub history: Option<History>,
    /// Replace the current surface when present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mount: Option<Mount>,
    /// Explicit language change. Absence preserves the previous language.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language_tag: Option<String>,
    /// Change the appearance of the entire shell, including future mounts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_mode: Option<crate::ThemeMode>,
    /// Relabel the existing drawer without remounting the current surface.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawer_labels: Option<crate::DrawerLabels>,
    /// Media hosts disclosed for runtime authorization on allowlisting hosts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub media_hosts: Option<Vec<String>>,
    /// Structured A2UI messages in renderer order.
    pub messages: Vec<Value>,
    /// Host work to start after rendering.
    pub requests: Vec<Request>,
}

struct Model {
    initial: Box<dyn Fn() -> Result<Value, SessionError>>,
    changes: Box<dyn Fn() -> Result<Changes, SessionError>>,
}

pub(super) struct Page {
    pub(super) context: PageContext,
    pub(super) tasks: Vec<Task>,
    surface: Option<&'static str>,
    attached: bool,
    model: Option<Model>,
    load: Option<Hook>,
    foreground: Option<Hook>,
    actions: BTreeMap<&'static str, (&'static str, Start)>,
}

impl Page {
    /// A fresh mailbox prevents old contexts from affecting the next page.
    pub(super) fn new(id: u32, last_request: u32) -> Self {
        Self {
            context: PageContext::new(id, last_request),
            tasks: Vec::new(),
            surface: None,
            attached: false,
            model: None,
            load: None,
            foreground: None,
            actions: BTreeMap::new(),
        }
    }

    /// Invalidate before dropping tasks. Their destructors may still own contexts.
    pub(super) fn invalidate(&mut self) -> u32 {
        let last_request = self.context.invalidate();
        self.tasks.clear();
        self.actions.clear();
        self.load = None;
        self.foreground = None;
        self.model = None;
        last_request
    }

    /// Check all routing information before decoding the action or calling app code.
    fn action(
        &mut self,
        id: u32,
        surface: &str,
        source: &str,
        name: &str,
        context: Value,
    ) -> Result<(), SessionError> {
        if self.context.id() != id || !self.attached {
            return Err(SessionError::WrongPage);
        }
        if self.surface != Some(surface) {
            return Err(SessionError::WrongSurface);
        }
        let (expected, start) = self.actions.get(name).ok_or(SessionError::UnknownAction)?;
        if source != *expected {
            return Err(SessionError::WrongSource);
        }
        if self.tasks.len() >= LIMIT {
            return Err(SessionError::Busy);
        }
        if !context.is_object() {
            return Err(SessionError::InvalidContext);
        }
        self.tasks.push(start(self.context.clone(), context)?);
        Ok(())
    }

    /// Only generated top-level changes can follow the initial root update.
    fn publish(&self, batch: &mut Batch) -> Result<(), SessionError> {
        if let (Some(surface), Some(model)) = (self.surface, &self.model) {
            for (path, value) in (model.changes)().map_err(|_| SessionError::InvalidPatch)? {
                if !path.starts_with('/') || path.len() == 1 || path[1..].contains('/') {
                    return Err(SessionError::InvalidPatch);
                }
                batch.messages.push(update(surface, &path, value));
            }
        }
        batch.requests = self.context.requests();
        Ok(())
    }
}

fn update(surface: &str, path: &str, value: Value) -> Value {
    // Move the value into the envelope rather than cloning large visible fields.
    let mut message = json!({"version":"1.0","updateDataModel":{"surfaceId":surface,"path":path}});
    message["updateDataModel"]["value"] = value;
    message
}

impl TertiumAppSession {
    /// Bind a typed model to one initial serialization and a per-turn change drain.
    pub fn set_model(
        &mut self,
        initial: impl Fn() -> Result<Value, SessionError> + 'static,
        changes: impl Fn() -> Result<Changes, SessionError> + 'static,
    ) -> Result<(), SessionError> {
        self.check_registration()?;
        if self.page.model.is_some() {
            return Err(SessionError::InvalidSeed);
        }
        self.page.model = Some(Model {
            initial: Box::new(initial),
            changes: Box::new(changes),
        });
        Ok(())
    }

    /// Install the one-time attachment hook.
    pub fn register_load(
        &mut self,
        load: impl Fn(PageContext) -> Task + 'static,
    ) -> Result<(), SessionError> {
        self.check_registration()?;
        if self.page.load.is_some() {
            return Err(SessionError::DuplicateAction);
        }
        self.page.load = Some(Box::new(load));
        Ok(())
    }

    /// Install an optional hook for returns to an attached page.
    pub fn register_foreground(
        &mut self,
        hook: impl Fn(PageContext) -> Task + 'static,
    ) -> Result<(), SessionError> {
        self.check_registration()?;
        if self.page.foreground.is_some() {
            return Err(SessionError::DuplicateAction);
        }
        self.page.foreground = Some(Box::new(hook));
        Ok(())
    }

    /// Register a typed payload decoder and its only permitted source.
    pub fn register_async<T: DeserializeOwned>(
        &mut self,
        name: &'static str,
        source: &'static str,
        start: impl Fn(PageContext, T) -> Task + 'static,
    ) -> Result<(), SessionError> {
        self.check_registration()?;
        if self.page.actions.contains_key(name) {
            return Err(SessionError::DuplicateAction);
        }
        self.page.actions.insert(
            name,
            (
                source,
                Box::new(move |ctx, value| {
                    let payload =
                        serde_json::from_value(value).map_err(|_| SessionError::InvalidContext)?;
                    Ok(start(ctx, payload))
                }),
            ),
        );
        Ok(())
    }

    /// Only a page factory may install state and handlers.
    fn check_registration(&self) -> Result<(), SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        if !self.configuring {
            return Err(SessionError::WrongPage);
        }
        Ok(())
    }

    /// Commit before returning. The old page contributes neither updates nor requests.
    fn mount(&mut self, entry: Entry, batch: &mut Batch) -> Result<(), SessionError> {
        let id = self
            .page
            .context
            .id()
            .checked_add(1)
            .ok_or(SessionError::Capacity)?;
        let last = self.page.invalidate();
        self.page = Page::new(id, last);
        self.routing.commit(&entry);
        batch.history = Some(entry.history);
        let mut mount = Mount {
            state: entry.state,
            page_instance_id: None,
            pattern: None,
            surface_id: None,
        };
        if let Some((spec, route)) = entry.page {
            let document: Value =
                serde_json::from_str(spec.surface_json).map_err(|_| SessionError::Configuration)?;
            let create = &document["createSurface"];
            if document["version"] != "1.0"
                || create["surfaceId"] != spec.surface_id
                || create.get("dataModel").is_some()
            {
                return Err(SessionError::Configuration);
            }
            self.page.surface = Some(spec.surface_id);
            // The factory borrows the session for registration, never for nested events.
            self.configuring = true;
            let configured = (spec.configure)(self, &route);
            self.configuring = false;
            configured.map_err(|error| {
                if error.is_fatal() {
                    error
                } else {
                    SessionError::Configuration
                }
            })?;
            let model = self.page.model.as_ref().ok_or(SessionError::InvalidSeed)?;
            let seed = (model.initial)().map_err(|_| SessionError::InvalidSeed)?;
            if !seed.is_object() {
                return Err(SessionError::InvalidSeed);
            }
            mount.page_instance_id = Some(id);
            mount.pattern = Some(spec.pattern);
            mount.surface_id = Some(spec.surface_id);
            batch.messages.push(document);
            batch.messages.push(update(spec.surface_id, "/", seed));
        }
        batch.mount = Some(mount);
        Ok(())
    }

    /// Notify the app first. An unattached page consults app state at load instead.
    fn transition(&mut self, foreground: bool) -> Result<(), SessionError> {
        if self.foreground == Some(foreground) {
            return Ok(());
        }
        let hook = self
            .page
            .foreground
            .as_ref()
            .filter(|_| foreground && self.page.attached);
        if hook.is_some() && self.page.tasks.len() >= LIMIT {
            return Err(SessionError::Busy);
        }
        self.foreground = Some(foreground);
        if let Some(app) = &self.lifecycle {
            app(if foreground {
                Lifecycle::Foregrounded
            } else {
                Lifecycle::Backgrounded
            });
        }
        if let Some(start) = hook {
            self.page.tasks.push(start(self.page.context.clone()));
        }
        Ok(())
    }

    /// Reject invalid input without consuming a sequence. A fatal error closes the session.
    pub fn dispatch_event(&mut self, event: Event) -> Result<Batch, SessionError> {
        if self.closed {
            return Err(SessionError::Closed);
        }
        if self.configuring {
            return Err(SessionError::InvalidEvent);
        }
        let result = self.turn(event);
        match &result {
            Ok(batch) => self.sequence = batch.sequence,
            Err(error) if error.is_fatal() => self.close(),
            Err(_) => {}
        }
        result
    }

    /// Validate first, then poll each active task at most once, including new tasks.
    fn turn(&mut self, event: Event) -> Result<Batch, SessionError> {
        let sequence = self.sequence.checked_add(1).ok_or(SessionError::Capacity)?;
        let mut batch = Batch {
            session_id: self.id,
            sequence,
            history: None,
            mount: None,
            language_tag: None,
            theme_mode: None,
            drawer_labels: None,
            media_hosts: None,
            messages: Vec::new(),
            requests: Vec::new(),
        };
        if self.foreground.is_none() != matches!(event, Event::Startup { .. }) {
            return Err(SessionError::InvalidEvent);
        }
        let mut entry = None;
        match event {
            Event::Startup { path, foreground } => {
                if let Some(path) = &path {
                    crate::Routing::validate_path(path)?;
                }
                if let Some(initialize) = self.initializer.take() {
                    self.routing.initializing = Some(path);
                    self.page.tasks.push(initialize(self.page.context.clone()));
                } else {
                    entry = self.startup(path)?;
                }
                self.foreground = Some(foreground);
            }
            Event::Navigate { path, mode } => {
                if let Some(destination) = &mut self.routing.initializing {
                    // A late Universal Link replaces the initial destination, not initialization.
                    crate::Routing::validate_path(&path)?;
                    *destination = Some(path);
                } else {
                    entry = self.routing.url(path, mode)?;
                }
            }
            Event::Attached { page_instance_id } => {
                if self.page.surface.is_none() || page_instance_id != self.page.context.id() {
                    return Err(SessionError::WrongPage);
                }
                if self.page.attached {
                    return Ok(batch);
                }
                self.page.attached = true;
                if let Some(load) = self.page.load.take() {
                    self.page.tasks.push(load(self.page.context.clone()));
                }
            }
            Event::Lifecycle { foreground } => self.transition(foreground)?,
            Event::Action {
                page_instance_id,
                surface_id,
                source_component_id,
                name,
                context,
            } => self.page.action(
                page_instance_id,
                &surface_id,
                &source_component_id,
                &name,
                context,
            )?,
            Event::Result {
                session_id,
                page_instance_id,
                request_id,
                request_kind,
                outcome,
            } => {
                if session_id == 0 || request_id == 0 {
                    return Err(SessionError::InvalidEvent);
                }
                // Never let a stale result drive unrelated tasks on a replacement page.
                if session_id != self.id
                    || page_instance_id != self.page.context.id()
                    || !self
                        .page
                        .context
                        .result(request_id, request_kind, outcome)?
                {
                    return Ok(batch);
                }
            }
            Event::Wake => self.scheduler.delivered(),
        }
        if entry.is_none() {
            let waker = Waker::from(self.scheduler.clone());
            let mut cx = Context::from_waker(&waker);
            self.page
                .tasks
                .retain_mut(|task| task.as_mut().poll(&mut cx).is_pending());
            if self.page.tasks.is_empty()
                && let Some(path) = self.routing.initializing.take()
            {
                entry = self.startup(path)?;
                // Only a newly scheduled saved-route task can be present here.
                self.page
                    .tasks
                    .retain_mut(|task| task.as_mut().poll(&mut cx).is_pending());
            }
            if entry.is_none() {
                entry = self.routing.finish(self.page.context.intent())?;
            }
        }
        batch.language_tag = self.page.context.language();
        (batch.theme_mode, batch.drawer_labels) = self.page.context.presentation();
        // Disclosure ships in the batch that follows the fetch that learned it,
        // ahead of any images rendered from later batches. The old page's
        // mailbox still lives here, so tasks polled this turn are captured.
        batch.media_hosts = self.page.context.media_host_disclosures();
        if let Some(entry) = entry {
            self.mount(entry, &mut batch)?;
        } else {
            self.page.publish(&mut batch)?;
        }
        Ok(batch)
    }
}

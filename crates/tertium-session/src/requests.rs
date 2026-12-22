//! Per-page host operations. No model, app state, or session pointer lives here.

use crate::{NavigationMode, Route, SessionError, page::LIMIT, routing::Intent};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    future::poll_fn,
    rc::Rc,
    task::Poll,
};

/// Session appearance. System follows subsequent platform changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    /// Follow the platform preference.
    #[default]
    System,
    /// Always use the light palette.
    Light,
    /// Always use the dark palette.
    Dark,
}

/// Localized shell text. Entries only relabel routes in the checked drawer.
#[derive(Debug, Serialize)]
pub struct DrawerLabels {
    /// Accessible name for opening the drawer.
    pub open: String,
    /// Accessible name for dismissing the drawer.
    pub close: String,
    /// Label for the navigation region.
    pub navigation: String,
    /// Label for the native Back action.
    pub back: String,
    /// Display labels keyed by the generated route pattern.
    pub entries: BTreeMap<String, String>,
}

type Completion = Rc<Cell<Option<Result<HostValue, RequestError>>>>;

/// Supported host calls. A delay does not provide a network reactor.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RequestKind {
    StorageGet {
        key: String,
    },
    StorageSet {
        key: String,
        value: String,
    },
    StorageRemove {
        key: String,
    },
    /// Ask the host to wait `ms` milliseconds before sending a result.
    /// The host can time out the request. Rust does not sleep on the UI thread.
    Delay {
        ms: u32,
    },
}

/// The expected result family for a request.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RequestTag {
    StorageGet,
    StorageSet,
    StorageRemove,
    Delay,
}

impl RequestKind {
    /// Remember the expected family before moving the request to the host.
    fn tag(&self) -> RequestTag {
        match self {
            Self::StorageGet { .. } => RequestTag::StorageGet,
            Self::StorageSet { .. } => RequestTag::StorageSet,
            Self::StorageRemove { .. } => RequestTag::StorageRemove,
            Self::Delay { .. } => RequestTag::Delay,
        }
    }
}

/// Result envelope from the host. Missing is distinct from success with a value.
#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Outcome {
    Ok {
        #[serde(default, deserialize_with = "present_string")]
        value: Option<String>,
    },
    #[serde(deserialize_with = "crate::page::empty_payload")]
    Missing,
    Error {
        code: RequestError,
    },
}

fn present_string<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    // Unit success omits the field. A stored JSON null arrives as the string "null".
    String::deserialize(input).map(Some)
}

/// Successful values after the runtime checks the expected result family.
#[derive(Debug, PartialEq, Eq)]
pub enum HostValue {
    Unit,
    Value(String),
    Missing,
}

/// Terminal request errors. A failed or interrupted request is not replayed.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RequestError {
    Quota,
    Unavailable,
    Timeout,
    Capacity,
    Cancelled,
}

impl std::fmt::Display for RequestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Do not include the request key or value.
        f.write_str(match self {
            Self::Quota => "Host storage quota exceeded",
            Self::Unavailable => "Host request unavailable",
            Self::Timeout => "Host request timed out",
            Self::Capacity => "Too many pending host requests",
            Self::Cancelled => "Host request cancelled",
        })
    }
}

impl std::error::Error for RequestError {}
/// Request data the host needs to start work and correlate its response.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub page_instance_id: u32,
    pub request_id: u32,
    #[serde(flatten)]
    pub kind: RequestKind,
}

/// A handle to the page's mailbox, not a borrow of the model.
#[derive(Clone)]
pub struct PageContext(Rc<RefCell<Mailbox>>);
impl PageContext {
    /// Carry the last request ID across page replacement.
    pub(super) fn new(id: u32, next_request: u32) -> Self {
        Self(Rc::new(RefCell::new(Mailbox {
            id,
            next_request,
            live: true,
            ..Mailbox::default()
        })))
    }

    /// False before task destructors run on replacement or close.
    pub fn is_active(&self) -> bool {
        self.0.borrow().live
    }

    /// Set the content language explicitly, independently of visible fields.
    pub fn set_language_tag(&self, tag: String) {
        let mut mailbox = self.0.borrow_mut();
        if mailbox.live {
            mailbox.language_tag = Some(tag);
        }
    }

    /// Publish a session appearance override without changing the manifest.
    pub fn set_theme_mode(&self, mode: ThemeMode) {
        let mut mailbox = self.0.borrow_mut();
        if mailbox.live {
            mailbox.theme_mode = Some(mode);
        }
    }

    /// Replace the translated labels without changing destinations or order.
    pub fn set_drawer_labels(&self, labels: DrawerLabels) {
        let mut mailbox = self.0.borrow_mut();
        if mailbox.live {
            mailbox.drawer_labels = Some(labels);
        }
    }

    /// Disclose media hosts for runtime authorization on hosts that enforce an
    /// allowlist. The controller discloses the hosts it learned from its own
    /// fetches; the session never scans model text for URLs.
    pub fn disclose_media_hosts(&self, hosts: impl IntoIterator<Item = impl AsRef<str>>) {
        let mut mailbox = self.0.borrow_mut();
        if mailbox.live {
            mailbox
                .media_hosts
                .extend(hosts.into_iter().map(|host| host.as_ref().to_owned()));
        }
    }

    /// Take the hosts disclosed since the previous batch; None when empty.
    pub(super) fn media_host_disclosures(&self) -> Option<Vec<String>> {
        let mut mailbox = self.0.borrow_mut();
        if !mailbox.live || mailbox.media_hosts.is_empty() {
            return None;
        }
        Some(std::mem::take(&mut mailbox.media_hosts))
    }

    /// Drain shell changes before navigation invalidates the sending context.
    pub(super) fn presentation(&self) -> (Option<ThemeMode>, Option<DrawerLabels>) {
        let mut mailbox = self.0.borrow_mut();
        (mailbox.theme_mode.take(), mailbox.drawer_labels.take())
    }

    /// Identify startup (zero) or a mounted page.
    pub(super) fn id(&self) -> u32 {
        self.0.borrow().id
    }

    /// Take the last navigation requested in this turn.
    pub(super) fn intent(&self) -> Option<Intent> {
        self.0.borrow_mut().intent.take()
    }

    /// Publish the language once, even if this turn also navigates.
    pub(super) fn language(&self) -> Option<String> {
        self.0.borrow_mut().language_tag.take()
    }

    /// Hand off each queued operation at most once.
    pub(super) fn requests(&self) -> Vec<Request> {
        std::mem::take(&mut self.0.borrow_mut().requests)
    }

    /// Cancel outstanding work and return the request counter for the next page.
    pub(super) fn invalidate(&self) -> u32 {
        let mut mailbox = self.0.borrow_mut();
        mailbox.live = false;
        mailbox.requests.clear();
        mailbox.intent = None;
        for (_, request) in std::mem::take(&mut mailbox.pending) {
            request.completion.set(Some(Err(RequestError::Cancelled)));
        }
        mailbox.next_request
    }

    /// Request typed navigation from this page instance.
    pub fn navigate(&self, route: Route, mode: NavigationMode) {
        self.queue_intent(Intent::Navigate(route, mode));
    }

    /// Request the pending route, or the fallback when no route is pending.
    pub fn resume_after_sign_in(&self, fallback: Route) {
        self.queue_intent(Intent::Resume(fallback));
    }

    /// Startup cannot navigate through a page context.
    fn queue_intent(&self, intent: Intent) {
        let mut mailbox = self.0.borrow_mut();
        if mailbox.live && mailbox.id != 0 {
            mailbox.intent = Some(intent);
        }
    }

    /// Queue typed host work on first poll and wait for its correlated result.
    pub async fn request(&self, kind: RequestKind) -> Result<HostValue, RequestError> {
        let completion = Rc::new(Cell::new(None));
        let id = {
            let mut mailbox = self.0.borrow_mut();
            if !mailbox.live {
                return Err(RequestError::Cancelled);
            }
            if mailbox.pending.len() >= LIMIT {
                return Err(RequestError::Capacity);
            }
            let id = mailbox
                .next_request
                .checked_add(1)
                .ok_or(RequestError::Capacity)?;
            mailbox.next_request = id;
            let tag = kind.tag();
            let page_instance_id = mailbox.id;
            mailbox.requests.push(Request {
                page_instance_id,
                request_id: id,
                kind,
            });
            mailbox.pending.insert(
                id,
                Pending {
                    tag,
                    completion: completion.clone(),
                },
            );
            id
        };
        let _wait = Wait {
            mailbox: &self.0,
            id,
        };
        poll_fn(|_| completion.take().map_or(Poll::Pending, Poll::Ready)).await
    }
}

// A dropped wait cannot leak a request slot or start work not yet handed off.
struct Wait<'a> {
    mailbox: &'a RefCell<Mailbox>,
    id: u32,
}
impl Drop for Wait<'_> {
    fn drop(&mut self) {
        // A select or cancellation can drop this wait before dispatch ends.
        let mut mailbox = self.mailbox.borrow_mut();
        mailbox.pending.remove(&self.id);
        mailbox
            .requests
            .retain(|request| request.request_id != self.id);
    }
}

#[derive(Default)]
struct Mailbox {
    id: u32,
    live: bool,
    next_request: u32,
    language_tag: Option<String>,
    theme_mode: Option<ThemeMode>,
    drawer_labels: Option<DrawerLabels>,
    media_hosts: Vec<String>,
    requests: Vec<Request>,
    intent: Option<Intent>,
    pending: BTreeMap<u32, Pending>,
}

struct Pending {
    tag: RequestTag,
    completion: Completion,
}

impl PageContext {
    /// Stale results do not resume tasks. Validate before consuming a live slot.
    pub(super) fn result(
        &self,
        request_id: u32,
        kind: RequestTag,
        outcome: Outcome,
    ) -> Result<bool, SessionError> {
        let mut mailbox = self.0.borrow_mut();
        let Some(pending) = mailbox.pending.get(&request_id) else {
            return Ok(false);
        };
        if pending.tag != kind {
            return Err(SessionError::WrongRequest);
        }
        let value = match (kind, outcome) {
            (RequestTag::StorageGet, Outcome::Ok { value: Some(value) }) => {
                Ok(HostValue::Value(value))
            }
            (RequestTag::StorageGet, Outcome::Missing) => Ok(HostValue::Missing),
            (kind, Outcome::Ok { value: None }) if kind != RequestTag::StorageGet => {
                Ok(HostValue::Unit)
            }
            (
                _,
                Outcome::Error {
                    code: code @ (RequestError::Unavailable | RequestError::Timeout),
                },
            ) => Err(code),
            (
                RequestTag::StorageSet,
                Outcome::Error {
                    code: RequestError::Quota,
                },
            ) => Err(RequestError::Quota),
            _ => return Err(SessionError::WrongRequest),
        };
        mailbox
            .pending
            .remove(&request_id)
            .unwrap()
            .completion
            .set(Some(value));
        Ok(true)
    }
}

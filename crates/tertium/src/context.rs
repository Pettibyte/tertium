//! Page-scoped updates and typed calls to host capabilities.

use crate::{
    Route,
    state::{AppState, PageState},
};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    cell::RefCell,
    fmt,
    rc::{Rc, Weak},
};
use tertium_session::{HostValue, NavigationMode, PageContext, RequestKind};

pub use tertium_session::RequestError;

/// Scoped app access and host services before the first page mounts.
pub struct StartupContext<A = ()> {
    page: PageContext,
    app: Weak<RefCell<A>>,
}

impl<A> StartupContext<A> {
    /// Bind generated startup code to a session scope.
    #[doc(hidden)]
    pub fn __from_page(page: PageContext, app: &AppState<A>) -> Self {
        Self {
            page,
            app: Rc::downgrade(&app.0),
        }
    }

    /// Read app state synchronously. Nested state access or a stale read panics.
    pub fn app<R>(&self, f: impl FnOnce(&A) -> R) -> R {
        assert!(self.page.is_active(), "inactive Tertium context");
        // Even reads take the exclusive guard to reject nested context access.
        let app = self.app.upgrade().expect("app dropped while active");
        f(&app.borrow_mut())
    }

    /// Edit app state unless the session has invalidated this context.
    pub fn app_mut(&self, f: impl FnOnce(&mut A)) {
        if self.page.is_active() {
            let app = self.app.upgrade().expect("app dropped while active");
            f(&mut app.borrow_mut());
        }
    }

    /// Set the language before the first surface mounts.
    pub fn set_language_tag(&self, tag: impl Into<String>) {
        self.page.set_language_tag(tag.into());
    }

    /// Apply a session appearance, independent of storage.
    pub fn set_theme_mode(&self, mode: crate::ThemeMode) {
        self.page.set_theme_mode(mode);
    }

    /// Supply translated navigation labels before the first mount.
    pub fn set_drawer_labels(&self, labels: crate::DrawerLabels) {
        self.page.set_drawer_labels(labels);
    }

    /// Get the host capabilities available during startup.
    pub fn system(&self) -> System {
        System {
            page: self.page.clone(),
        }
    }
}

/// A page-scoped handle. State borrows cannot nest or cross an await.
/// After cancellation, writes do nothing and reads panic.
pub struct ActionContext<M, A = (), L = ()> {
    pub(crate) scope: StartupContext<A>,
    pub(crate) state: Weak<RefCell<PageState<M, L>>>,
}

impl<M, A, L> Clone for ActionContext<M, A, L> {
    fn clone(&self) -> Self {
        // A retained handle must not keep state alive after cancellation.
        Self {
            scope: StartupContext {
                page: self.scope.page.clone(),
                app: self.scope.app.clone(),
            },
            state: self.state.clone(),
        }
    }
}

impl<M, A, L> ActionContext<M, A, L> {
    fn with_state<R>(&self, f: impl FnOnce(&mut PageState<M, L>) -> R) -> R {
        // Use the same borrow guard across all three state domains.
        self.scope.app(|_| {
            let state = self.state.upgrade().expect("page dropped while active");
            f(&mut state.borrow_mut())
        })
    }

    /// Read the current model, including earlier edits in this turn, not host drafts.
    pub fn read<R>(&self, f: impl FnOnce(&M) -> R) -> R {
        self.with_state(|state| f(&state.model))
    }

    /// Edit visible fields. Only the first edit in a turn clones the model.
    pub fn update(&self, f: impl FnOnce(&mut M))
    where
        M: Clone,
    {
        if self.scope.page.is_active() {
            self.with_state(|state| {
                state.before.get_or_insert_with(|| state.model.clone());
                f(&mut state.model);
            });
        }
    }

    /// Read private state for this page instance.
    pub fn local<R>(&self, f: impl FnOnce(&L) -> R) -> R {
        self.with_state(|state| f(&state.local))
    }

    /// Edit private page state without producing a renderer update.
    pub fn local_mut(&self, f: impl FnOnce(&mut L)) {
        if self.scope.page.is_active() {
            self.with_state(|state| f(&mut state.local));
        }
    }

    /// Read state shared across routes in this session.
    pub fn app<R>(&self, f: impl FnOnce(&A) -> R) -> R {
        self.scope.app(f)
    }

    /// Edit state shared across routes in this session.
    pub fn app_mut(&self, f: impl FnOnce(&mut A)) {
        self.scope.app_mut(f);
    }

    /// Set the content language for the host without a model field.
    pub fn set_language_tag(&self, tag: impl Into<String>) {
        self.scope.set_language_tag(tag);
    }

    /// Change the appearance of this session without recreating the page.
    pub fn set_theme_mode(&self, mode: crate::ThemeMode) {
        self.scope.set_theme_mode(mode);
    }

    /// Relabel the current drawer in manifest order.
    pub fn set_drawer_labels(&self, labels: crate::DrawerLabels) {
        self.scope.set_drawer_labels(labels);
    }

    /// Request a destination in a new history entry.
    pub fn navigate(&self, destination: impl Into<Route>) {
        self.scope
            .page
            .navigate(destination.into(), NavigationMode::Push);
    }

    /// Request a destination in the current history entry.
    pub fn replace(&self, destination: impl Into<Route>) {
        self.scope
            .page
            .navigate(destination.into(), NavigationMode::Replace);
    }

    /// From the sign-in page, retry the pending destination or use the fallback.
    pub fn resume_after_sign_in(&self, fallback: impl Into<Route>) {
        self.scope.page.resume_after_sign_in(fallback.into());
    }

    /// Get the host capabilities for this page.
    pub fn system(&self) -> System {
        self.scope.system()
    }

    /// Wait for a host delay response. A closed page cannot apply later updates.
    pub async fn delay(&self, ms: u32) -> Result<(), RequestError> {
        match self.scope.page.request(RequestKind::Delay { ms }).await? {
            HostValue::Unit => Ok(()),
            _ => Err(RequestError::Unavailable),
        }
    }
}

/// Host capabilities scoped to a page instance.
#[derive(Clone)]
pub struct System {
    page: PageContext,
}

impl System {
    /// Get the app's local key-value store. Do not store secrets in it.
    pub fn storage(&self) -> Storage {
        Storage {
            page: self.page.clone(),
        }
    }
}

/// The app's local key-value store with Serde JSON values.
#[derive(Clone)]
pub struct Storage {
    page: PageContext,
}

/// Why a storage call failed. A missing key is not an error.
#[derive(Debug)]
pub enum StorageError {
    /// The key is blank or contains control characters.
    InvalidKey,
    /// The value could not be encoded as JSON.
    Encode(serde_json::Error),
    /// The stored value could not be decoded as the requested type.
    Decode(serde_json::Error),
    /// The host request failed, for example because storage was unavailable or full.
    Request(RequestError),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKey => f.write_str("Invalid storage key"),
            Self::Encode(error) => write!(f, "Cannot encode storage value: {error}"),
            Self::Decode(error) => write!(f, "Cannot decode storage value: {error}"),
            Self::Request(error) => write!(f, "Storage request failed: {error}"),
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidKey => None,
            Self::Encode(error) | Self::Decode(error) => Some(error),
            Self::Request(error) => Some(error),
        }
    }
}

impl Storage {
    /// Read a typed value. An absent key returns `Ok(None)`.
    pub async fn get<T: DeserializeOwned>(&self, key: &str) -> Result<Option<T>, StorageError> {
        let key = storage_key(key)?;
        match self.request(RequestKind::StorageGet { key }).await? {
            HostValue::Value(value) => serde_json::from_str(&value)
                .map(Some)
                .map_err(StorageError::Decode),
            HostValue::Missing => Ok(None),
            HostValue::Unit => Err(StorageError::Request(RequestError::Unavailable)),
        }
    }

    /// Encode and store a value. Success means the host accepted the write.
    pub async fn set<T: Serialize + ?Sized>(
        &self,
        key: &str,
        value: &T,
    ) -> Result<(), StorageError> {
        let key = storage_key(key)?;
        let value = serde_json::to_string(value).map_err(StorageError::Encode)?;
        self.request_unit(RequestKind::StorageSet { key, value })
            .await
    }

    /// Remove a value. An absent key also returns success.
    pub async fn remove(&self, key: &str) -> Result<(), StorageError> {
        let key = storage_key(key)?;
        self.request_unit(RequestKind::StorageRemove { key }).await
    }

    async fn request(&self, kind: RequestKind) -> Result<HostValue, StorageError> {
        self.page.request(kind).await.map_err(StorageError::Request)
    }

    async fn request_unit(&self, kind: RequestKind) -> Result<(), StorageError> {
        match self.request(kind).await? {
            HostValue::Unit => Ok(()),
            _ => Err(StorageError::Request(RequestError::Unavailable)),
        }
    }
}

fn storage_key(key: &str) -> Result<String, StorageError> {
    if key.trim().is_empty() || key.chars().any(char::is_control) {
        return Err(StorageError::InvalidKey);
    }
    Ok(key.into())
}

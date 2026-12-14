//! Own typed state in generated factories. The session sees only serialization callbacks.

use crate::{ActionContext, Lifecycle, SessionError, StartupContext, TertiumAppSession, Value};
use serde::Serialize;
use std::{cell::RefCell, rc::Rc};
use tertium_session::PageContext;

/// Generated field comparisons produce a complete turn or a serialization error.
pub trait Changes {
    /// Encode unequal top-level fields in declaration order.
    fn changes(&self, before: &Self) -> serde_json::Result<Vec<(String, Value)>>;
}

/// One owner-thread app shared by the generated route and lifecycle closures.
pub struct AppState<A>(pub(crate) Rc<RefCell<A>>);

impl<A> Clone for AppState<A> {
    fn clone(&self) -> Self {
        // Clone the handle, never the app.
        Self(self.0.clone())
    }
}

impl<A> AppState<A> {
    /// Wrap the app created by the generated session factory.
    pub fn new(app: A) -> Self {
        Self(Rc::new(RefCell::new(app)))
    }

    /// Give an access check a read-only view of the app.
    pub fn read<R>(&self, check: impl FnOnce(&A) -> R) -> R {
        check(&self.0.borrow())
    }

    /// Finish the app hook before the session starts the page hook.
    pub fn lifecycle(&self, event: Lifecycle, hook: fn(&mut A, Lifecycle)) {
        hook(&mut self.0.borrow_mut(), event);
    }
}

/// Only the visible model has a baseline. Local state never crosses the bridge.
pub(crate) struct PageState<M, L> {
    pub(crate) model: M,
    pub(crate) before: Option<M>,
    pub(crate) local: L,
}

/// All handlers on this page share a single typed state allocation.
pub struct PageFactory<M, A, L> {
    state: Rc<RefCell<PageState<M, L>>>,
    app: AppState<A>,
}

impl<M, A, L> Clone for PageFactory<M, A, L> {
    fn clone(&self) -> Self {
        // Registration must not clone M, A or L.
        Self {
            state: self.state.clone(),
            app: self.app.clone(),
        }
    }
}

impl<M: Changes + Serialize + Default + Clone + 'static, A, L: Default + 'static>
    PageFactory<M, A, L>
{
    /// Install snapshot and end-of-turn callbacks for a fresh page instance.
    pub fn install(
        session: &mut TertiumAppSession,
        app: &AppState<A>,
    ) -> Result<Self, SessionError> {
        let state = Rc::new(RefCell::new(PageState {
            model: M::default(),
            before: None,
            local: L::default(),
        }));
        let mount = state.clone();
        let drain = state.clone();
        session.set_model(
            move || {
                serde_json::to_value(&mount.borrow().model).map_err(|_| SessionError::InvalidSeed)
            },
            move || {
                // Take the baseline even on failure. Never emit a partial batch.
                let mut state = drain.borrow_mut();
                let Some(before) = state.before.take() else {
                    return Ok(Vec::new());
                };
                state
                    .model
                    .changes(&before)
                    .map_err(|_| SessionError::InvalidPatch)
            },
        )?;
        Ok(Self {
            state,
            app: app.clone(),
        })
    }

    /// Contexts cannot retain app or page data beyond the session's lifetime.
    pub fn context(&self, page: PageContext) -> ActionContext<M, A, L> {
        ActionContext {
            scope: StartupContext::__from_page(page, &self.app),
            state: Rc::downgrade(&self.state),
        }
    }
}

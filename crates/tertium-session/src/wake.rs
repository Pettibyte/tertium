//! Only this scheduler token crosses threads. The callback posts a registration
//! ID to the owner queue; it must never enter a session synchronously.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    task::Wake,
};

pub(super) struct Scheduler {
    post: Arc<dyn Fn() + Send + Sync>,
    pending: AtomicBool,
    closed: AtomicBool,
}

impl Scheduler {
    /// Share one notification slot among all local tasks.
    pub(super) fn new(post: Arc<dyn Fn() + Send + Sync>) -> Arc<Self> {
        Arc::new(Self {
            post,
            pending: false.into(),
            closed: false.into(),
        })
    }

    /// Clear before polling so a self-wake schedules a later turn.
    pub(super) fn delivered(&self) {
        self.pending.swap(false, Ordering::AcqRel);
    }

    /// A post racing with close resolves to an absent host registration.
    pub(super) fn close(&self) {
        self.closed.store(true, Ordering::Release);
    }
}

impl Wake for Scheduler {
    fn wake(self: Arc<Self>) {
        // Owned and borrowed wakes share the same coalescing rule.
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        // Publish worker writes even if another task already posted a wake.
        if !self.pending.swap(true, Ordering::AcqRel) && !self.closed.load(Ordering::Acquire) {
            (self.post)();
        }
    }
}

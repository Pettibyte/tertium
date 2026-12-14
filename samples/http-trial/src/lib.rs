//! Owner-only state for two trial sessions. Transports can only post tagged outcomes.

use std::cell::RefCell;

/// State codes shared with the small JavaScript host.
#[repr(u32)]
#[derive(Clone, Copy, Default, PartialEq)]
pub enum State {
    /// No live registration.
    #[default]
    Closed,
    /// Open with no request.
    Idle,
    /// Waiting for a result or foreground delivery.
    Pending,
    /// Received the expected response body.
    Success,
    /// The deadline elapsed.
    Timeout,
    /// Any other transport or body failure.
    Failed,
}

#[derive(Default)]
struct Session {
    generation: u32,
    state: State,
    background: bool,
    deferred: Option<State>,
}

thread_local! {
    static SESSIONS: RefCell<[Session; 2]> = RefCell::default();
}

/// Replace a route or close a session. Invalidate queued deliveries before cancellation.
#[unsafe(no_mangle)]
pub extern "C" fn reset(slot: usize, close: bool) {
    SESSIONS.with_borrow_mut(|sessions| {
        let s = &mut sessions[slot];
        s.generation += 1;
        s.deferred = None;
        s.background &= !close;
        s.state = if close { State::Closed } else { State::Idle };
    });
}

/// Start one request on an idle route and return its delivery tag.
#[unsafe(no_mangle)]
pub extern "C" fn start(slot: usize) -> u32 {
    SESSIONS.with_borrow_mut(|sessions| {
        let s = &mut sessions[slot];
        assert!(s.state == State::Idle);
        s.state = State::Pending;
        s.generation
    })
}

/// Apply only the first matching result. The host supplies a valid State code.
#[unsafe(no_mangle)]
pub extern "C" fn deliver(slot: usize, generation: u32, result: State) {
    SESSIONS.with_borrow_mut(|sessions| {
        let s = &mut sessions[slot];
        if s.generation != generation || s.state != State::Pending || s.deferred.is_some() {
            return;
        }
        if s.background {
            s.deferred = Some(result);
        } else {
            s.state = result;
        }
    });
}

/// Hold visible changes until the simulated foreground transition.
#[unsafe(no_mangle)]
pub extern "C" fn background(slot: usize, value: bool) {
    SESSIONS.with_borrow_mut(|sessions| {
        let s = &mut sessions[slot];
        s.background = value;
        if !value && let Some(result) = s.deferred.take() {
            s.state = result;
        }
    });
}

/// Read visible state without driving the transport.
#[unsafe(no_mangle)]
pub extern "C" fn state(slot: usize) -> State {
    SESSIONS.with_borrow(|sessions| sessions[slot].state)
}

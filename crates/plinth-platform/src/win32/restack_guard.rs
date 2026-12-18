//! Counts z-order re-stacks and pauses them when another app keeps undoing
//! the order Plinth sets, notifying the controller once when the breaker
//! trips.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use plinth_core::restack::{RESTACK_PAUSE, RestackLimiter};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win32::{messages, runtime};

thread_local! {
    // Process state: whether a re-stack is currently being made in answer to
    // another program's window change.
    static REACTING: Cell<bool> = const { Cell::new(false) };
    // Process state: recent re-stack times and the pause when the breaker
    // tripped, kept for the UI thread's lifetime.
    static LIMITER: RefCell<RestackLimiter> = RefCell::new(RestackLimiter::default());
}

struct ReactingGuard {
    previous: bool,
}

impl ReactingGuard {
    fn enter() -> Self {
        let previous = REACTING.with(|cell| cell.replace(true));
        Self { previous }
    }
}

impl Drop for ReactingGuard {
    fn drop(&mut self) {
        REACTING.with(|cell| cell.set(self.previous));
    }
}

/// Runs a re-stack Plinth makes in answer to another program's window change,
/// so the breaker counts it and can pause it. Returns `T::default()` without
/// calling `reaction` while paused.
pub(crate) fn react<T: Default>(reaction: impl FnOnce() -> T) -> T {
    if is_paused() {
        return T::default();
    }
    let _guard = ReactingGuard::enter();
    reaction()
}

/// Whether re-stacking is paused now.
fn is_paused() -> bool {
    let now = Instant::now();
    LIMITER.with_borrow(|limiter| limiter.is_paused(now))
}

/// Records one z-order move. When it trips the breaker, logs a debug line
/// and posts `messages::RESTACK_PAUSED` to the controller without holding
/// the limiter borrow across the post. Moves outside `react` are ignored.
pub(crate) fn note_move() {
    if !REACTING.with(Cell::get) {
        return;
    }
    let tripped = LIMITER.with_borrow_mut(|limiter| limiter.record(Instant::now()));
    if !tripped {
        return;
    }
    tracing::debug!(
        seconds = RESTACK_PAUSE.as_secs(),
        "re-stacking is paused because another app keeps moving windows"
    );
    let Some(controller) = runtime::controller_window() else {
        return;
    };
    // SAFETY: posting to our own live controller window; a post to a
    // destroyed window just fails and is ignored.
    unsafe {
        let _ = PostMessageW(
            Some(controller),
            messages::RESTACK_PAUSED,
            WPARAM(0),
            LPARAM(0),
        );
    }
}

#[cfg(test)]
mod tests {
    use plinth_core::restack::RESTACK_LIMIT;

    use super::*;

    #[test]
    fn moves_outside_react_never_trip() {
        for _ in 0..100 {
            note_move();
        }
        assert!(!is_paused());
    }

    #[test]
    fn react_runs_the_closure_and_returns_its_value() {
        assert_eq!(react(|| 42), 42);
    }

    #[test]
    fn react_trips_and_then_returns_default_without_running() {
        assert!(runtime::controller_window().is_none());
        react(|| {
            for _ in 0..RESTACK_LIMIT {
                note_move();
            }
            assert!(!is_paused());
            note_move();
            assert!(is_paused());
        });
        let mut ran = false;
        let result = react(|| {
            ran = true;
            7
        });
        assert_eq!(result, 0);
        assert!(!ran);
    }
}

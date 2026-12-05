//! Stopping an extraction part-way. A [`Stop`] is shared between whoever may stop the
//! extraction and the extraction itself, which checks it between steps, while downloading and
//! while Java runs. See `docs/specs/data-sources.md`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A signal to stop an extraction. Clones share one signal.
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    /// A signal that hasn't been given.
    pub fn new() -> Stop {
        Stop::default()
    }

    /// Gives the signal: the extraction stops at its next check.
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether the signal has been given.
    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether `stop`, if there is one, has been given.
pub(crate) fn given(stop: Option<&Stop>) -> bool {
    stop.is_some_and(Stop::is_stopped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_share_the_signal() {
        let stop = Stop::new();
        let other = stop.clone();
        assert!(!other.is_stopped() && !given(Some(&other)) && !given(None));
        stop.stop();
        assert!(other.is_stopped() && given(Some(&other)));
    }
}

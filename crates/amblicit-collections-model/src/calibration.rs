//! Test-only guard faults for calibrating the conformance corpus.
//!
//! Compiled only with the `calibration` feature. A fault is active only on the
//! calling thread and only inside [`with_fault`].

use std::cell::Cell;

/// A guard the calibration tests may disable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Skip the whole-candidate capacity check.
    OmitCapacity,
    /// Skip recording range support for a traversal.
    OmitRangeSupport,
    /// Skip the owner-survival check.
    OmitOwnerSurvival,
}

thread_local! {
    static ACTIVE: Cell<Option<Fault>> = const { Cell::new(None) };
}

/// Runs `f` with `fault` active on this thread, then clears it.
pub fn with_fault<T>(fault: Fault, f: impl FnOnce() -> T) -> T {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            ACTIVE.with(|active| active.set(None));
        }
    }
    ACTIVE.with(|active| active.set(Some(fault)));
    let _reset = Reset;
    f()
}

pub(crate) fn active(fault: Fault) -> bool {
    ACTIVE.with(|active| active.get() == Some(fault))
}

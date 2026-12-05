//! This module owns schedules: rules a worker uses to pick the next ready step.
//!
//! A schedule sees only how many steps are ready (in canonical order) and how many failures have occurred.
//! It may ask to stop; a conforming evaluator ignores that (A6) and continues.

/// A schedule's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Run the ready step at this index (taken modulo the ready count).
    Index(usize),
    /// This worker would stop here.
    Stop,
}

/// A rule for choosing the next ready step.
pub trait Schedule {
    /// Choose among `ready` ready steps (at least one), after `failures` failures so far.
    fn pick(&mut self, ready: usize, failures: usize) -> Pick;
}

/// The standard schedules every witness runs under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standard {
    /// Always the first ready step.
    Source,
    /// Always the last.
    Reverse,
    /// The middle one.
    Middle,
    /// First and last alternately; holds its turn.
    Alternating(bool),
    /// Pseudo-random with a seed (splitmix64).
    Seeded(u64),
    /// Last ready step, and asks to stop once anything failed.
    StopEarly,
}

impl Standard {
    /// The eight schedules of the witness suite, freshly constructed.
    #[must_use]
    pub fn eight() -> Vec<(&'static str, Standard)> {
        vec![
            ("source", Standard::Source),
            ("reverse", Standard::Reverse),
            ("middle", Standard::Middle),
            ("alternating", Standard::Alternating(false)),
            ("seed-1", Standard::Seeded(1)),
            ("seed-2", Standard::Seeded(2)),
            ("seed-3", Standard::Seeded(3)),
            ("stop-early", Standard::StopEarly),
        ]
    }
}

impl Schedule for Standard {
    fn pick(&mut self, ready: usize, failures: usize) -> Pick {
        let last = ready.saturating_sub(1);
        match self {
            Standard::StopEarly if failures > 0 => Pick::Stop,
            Standard::Source => Pick::Index(0),
            Standard::Reverse | Standard::StopEarly => Pick::Index(last),
            Standard::Middle => Pick::Index(ready / 2),
            Standard::Alternating(turn) => {
                *turn = !*turn;
                Pick::Index(if *turn { 0 } else { last })
            }
            Standard::Seeded(state) => {
                *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut z = *state;
                z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                z ^= z >> 31;
                let n = u64::try_from(ready.max(1)).unwrap_or(u64::MAX);
                Pick::Index(usize::try_from(z % n).unwrap_or(0))
            }
        }
    }
}

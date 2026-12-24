//! This module owns the sum of a fold's round charges.
//!
//! A round maps the state before it to its cost and the state after it. It
//! must be a function of that state alone, so equal states always cost the
//! same and lead to the same successor.
use super::Cost;

/// The cost of `bound` rounds from `state`, and the state after the last one.
///
/// `None` when a round has no established cost or the sum overflows, exactly
/// as if every round were evaluated and added in order.
pub(super) fn charge_rounds<S: Clone + PartialEq>(
    mut state: S,
    bound: u64,
    mut round: impl FnMut(&S) -> Option<(Cost, S)>,
) -> Option<(Cost, S)> {
    let mut total = Cost::default();
    let mut left = bound;
    while left > 0 {
        let (cost, next) = round(&state)?;
        if next == state {
            // A fixed point: every remaining round costs the same.
            return Some((total.add(cost.times(left)?)?, state));
        }
        total = total.add(cost)?;
        state = next;
        left -= 1;
    }
    Some((total, state))
}

#[cfg(test)]
mod tests;

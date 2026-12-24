//! This module owns the sum of a fold's round charges.
//!
//! A round maps the state before it to its cost and the state after it. It
//! must be a function of that state alone, so equal states always cost the
//! same and lead to the same successor. Once a state recurs, the rounds since
//! its last occurrence therefore repeat until the bound, and their cost is
//! multiplied instead of evaluated again.
use super::Cost;

/// The cost of `bound` rounds from `state`, and the state after the last one.
///
/// `None` when a round has no established cost or the sum overflows, exactly
/// as if every round were evaluated and added in order. Costs are never
/// negative, so that ordered sum overflows precisely when the total does,
/// however the total is grouped.
///
/// Recurrence is found with Brent's algorithm: the state is compared with one
/// earlier state, the mark, which moves forward at doubling distances. A state
/// that starts repeating with period `p` after `m` rounds is evaluated fewer
/// than `2 * max(m + 1, p) + 2 * p` times, and only the mark is retained.
pub(super) fn charge_rounds<S: Clone + PartialEq>(
    mut state: S,
    bound: u64,
    mut round: impl FnMut(&S) -> Option<(Cost, S)>,
) -> Option<(Cost, S)> {
    let mut total = Cost::default();
    let mut left = bound;
    let mut mark = state.clone();
    // Rounds since the mark, their cost, and the distance to the next mark.
    let (mut since, mut lap, mut distance) = (0_u64, Cost::default(), 1_u64);
    while left > 0 {
        let (cost, next) = round(&state)?;
        if next == state {
            // A fixed point: every remaining round costs the same.
            return Some((total.add(cost.times(left)?)?, state));
        }
        total = total.add(cost)?;
        state = next;
        left -= 1;
        since += 1;
        lap = lap.add(cost)?;
        if state == mark {
            // Whole laps return to this state; only a partial lap is left.
            total = total.add(lap.times(left / since)?)?;
            for _ in 0..left % since {
                let (cost, next) = round(&state)?;
                total = total.add(cost)?;
                state = next;
            }
            return Some((total, state));
        }
        if since == distance {
            mark = state.clone();
            (since, lap) = (0, Cost::default());
            distance = distance.saturating_mul(2);
        }
    }
    Some((total, state))
}

#[cfg(test)]
mod tests;

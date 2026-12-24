//! Oracles: direct expansion, which evaluates and adds every round in order,
//! for small bounds; an exact 128-bit closed form for bounds too large to
//! expand. Both are written here, independently of `charge_rounds`.
use super::{charge_rounds, Cost};
use crate::target_ir::effect_costs::TypeShapes;
use crate::target_ir::fold_work::{reachable::Reach, Meter};
use crate::{
    compile_to_core, parse_module, CompilerContext, CoreBudget, CoreCostSchedule, CoreModule,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

type Charge = (u64, u64);

/// Every charge component and the complete final state, or a refusal.
type Outcome<S> = Option<(Charge, S)>;

/// The reference: evaluate every round and add its charge, with no shortcut.
fn direct<S>(
    mut state: S,
    bound: u64,
    mut round: impl FnMut(&S) -> Option<(Cost, S)>,
) -> Outcome<S> {
    let (mut steps, mut bytes) = (0_u64, 0_u64);
    for _ in 0..bound {
        let (cost, next) = round(&state)?;
        steps = steps.checked_add(cost.steps)?;
        bytes = bytes.checked_add(cost.bytes)?;
        state = next;
    }
    Some(((steps, bytes), state))
}

fn optimized<S: Clone + PartialEq>(
    state: S,
    bound: u64,
    round: impl FnMut(&S) -> Option<(Cost, S)>,
) -> Outcome<S> {
    charge_rounds(state, bound, round).map(|(cost, state)| ((cost.steps, cost.bytes), state))
}

/// States `0..charges.len()` in order; the last one returns to `prefix`.
#[derive(Debug)]
struct Sequence {
    prefix: usize,
    charges: Vec<Charge>,
}

impl Sequence {
    /// Unequal, pairwise distinct charges in every round.
    fn new(prefix: usize, period: usize) -> Self {
        let charges = (1..=u64::try_from(prefix + period).unwrap())
            .map(|n| (n * n + 1, 1_000 * n * n * n + 7))
            .collect();
        Self { prefix, charges }
    }

    fn period(&self) -> usize {
        self.charges.len() - self.prefix
    }

    #[allow(clippy::unnecessary_wraps)] // the signature of a round
    fn round(&self, state: usize) -> Option<(Cost, usize)> {
        let (steps, bytes) = self.charges[state];
        let next = if state + 1 == self.charges.len() {
            self.prefix
        } else {
            state + 1
        };
        Some((Cost { steps, bytes }, next))
    }

    /// The exact outcome: prefix, whole laps, then a partial lap.
    fn closed_form(&self, bound: u64) -> Outcome<usize> {
        let sum = |charges: &[Charge]| {
            charges.iter().fold((0_u128, 0_u128), |sum, charge| {
                (sum.0 + u128::from(charge.0), sum.1 + u128::from(charge.1))
            })
        };
        let prefix = u64::try_from(self.prefix).unwrap();
        if bound < prefix {
            let state = usize::try_from(bound).unwrap();
            let (steps, bytes) = sum(&self.charges[..state]);
            return Some((
                (u64::try_from(steps).ok()?, u64::try_from(bytes).ok()?),
                state,
            ));
        }
        let period = u64::try_from(self.period()).unwrap();
        let laps = u128::from((bound - prefix) / period);
        let state = self.prefix + usize::try_from((bound - prefix) % period).unwrap();
        let before = sum(&self.charges[..state]);
        let lap = sum(&self.charges[self.prefix..]);
        Some((
            (
                u64::try_from(before.0 + laps * lap.0).ok()?,
                u64::try_from(before.1 + laps * lap.1).ok()?,
            ),
            state,
        ))
    }

    /// The optimized outcome and how many rounds it evaluated. Panics past
    /// `limit` evaluations, so a missed cycle fails instead of hanging.
    fn counted(&self, bound: u64, limit: usize) -> (Outcome<usize>, usize) {
        let mut evaluated = 0;
        let outcome = optimized(0, bound, |state| {
            evaluated += 1;
            assert!(
                evaluated <= limit,
                "prefix {}, period {}, bound {bound}: evaluated more than {limit} rounds",
                self.prefix,
                self.period()
            );
            self.round(*state)
        });
        (outcome, evaluated)
    }

    /// An evaluation limit that depends only on the prefix and the period.
    fn limit(&self) -> usize {
        2 * (self.prefix + 1).max(self.period()) + 2 * self.period()
    }
}

#[test]
fn a_period_two_state_agrees_with_direct_expansion() {
    let sequence = Sequence::new(0, 2);
    for bound in 0..=9 {
        let expected = direct(0, bound, |state| sequence.round(*state));
        assert_eq!(
            optimized(0, bound, |state| sequence.round(*state)),
            expected,
            "bound {bound}"
        );
        assert_eq!(sequence.closed_form(bound), expected, "bound {bound}");
    }
}

#[test]
fn every_prefix_and_remainder_agrees_with_direct_expansion() {
    for prefix in 0..=9 {
        for period in 1..=9 {
            let sequence = Sequence::new(prefix, period);
            for bound in 0..=80 {
                let expected = direct(0, bound, |state| sequence.round(*state));
                assert_eq!(
                    optimized(0, bound, |state| sequence.round(*state)),
                    expected,
                    "prefix {prefix}, period {period}, bound {bound}"
                );
                assert_eq!(sequence.closed_form(bound), expected);
            }
        }
    }
}

#[test]
fn a_repeating_state_is_evaluated_independently_of_the_bound() {
    const LARGE: u64 = 1_000_000_000_000;
    for prefix in 0..=9 {
        for period in 2..=9 {
            let sequence = Sequence::new(prefix, period);
            for bound in LARGE..=LARGE + 9 {
                let (outcome, _) = sequence.counted(bound, sequence.limit());
                assert!(outcome.is_some());
                assert_eq!(outcome, sequence.closed_form(bound));
            }
        }
    }
}

#[test]
fn a_fixed_point_is_evaluated_once() {
    for prefix in 0..=9 {
        let sequence = Sequence::new(prefix, 1);
        let (outcome, evaluated) = sequence.counted(1_000_000_000_000, prefix + 1);
        assert_eq!(outcome, sequence.closed_form(1_000_000_000_000));
        assert_eq!(evaluated, prefix + 1);
    }
}

/// Lap charges of 2^62 on one component: the sum reaches `u64::MAX` exactly at
/// bound 7 and passes it at bound 8. Every refusal must match direct expansion,
/// whether whole laps or the partial lap after them overflow.
#[test]
fn overflow_is_refused_exactly_where_direct_expansion_refuses() {
    let large = (1_u64 << 62) - 1;
    for prefix in [vec![], vec![(0, 0)], vec![(5, 0), (0, 5), (3, 3)]] {
        for lap in [
            [(large, 1), (1, 1)],
            [(1, large), (1, 1)],
            [(1, 1), (large, large)],
        ] {
            let mut charges = prefix.clone();
            charges.extend(lap);
            let sequence = Sequence {
                prefix: prefix.len(),
                charges,
            };
            for bound in 0..=40 {
                let expected = direct(0, bound, |state| sequence.round(*state));
                assert_eq!(
                    optimized(0, bound, |state| sequence.round(*state)),
                    expected,
                    "{sequence:?}, bound {bound}"
                );
                assert_eq!(sequence.closed_form(bound), expected);
            }
        }
    }
    let exact = Sequence {
        prefix: 0,
        charges: vec![(large, 1), (1, 1)],
    };
    let at = |bound| optimized(0, bound, |state| exact.round(*state));
    assert_eq!(at(7), Some(((u64::MAX, 7), 1)));
    assert_eq!(at(8), None);
}

/// Whole laps of a cycle too long to expand overflow, on each component.
#[test]
fn a_large_repeating_bound_overflows_without_expansion() {
    let sequence = Sequence::new(3, 4);
    let limit = sequence.limit();
    assert_eq!(sequence.counted(u64::MAX, limit).0, None);
    // The largest bound whose charge fits, by the closed form.
    let (mut fits, mut refused) = (0, u64::MAX);
    while refused - fits > 1 {
        let middle = fits + (refused - fits) / 2;
        if sequence.closed_form(middle).is_some() {
            fits = middle;
        } else {
            refused = middle;
        }
    }
    assert!(fits > 1_000_000_000);
    assert_eq!(sequence.counted(fits, limit).0, sequence.closed_form(fits));
    assert_eq!(sequence.counted(refused, limit).0, None);
}

#[test]
fn an_unestablished_round_is_refused_only_when_reached() {
    let sequence = Sequence::new(5, 2);
    let round = |state: &usize| (*state != 3).then(|| sequence.round(*state)).flatten();
    for bound in 0..=20 {
        let outcome = optimized(0, bound, round);
        assert_eq!(outcome, direct(0, bound, round), "bound {bound}");
        assert_eq!(outcome.is_some(), bound <= 3, "bound {bound}");
    }
}

/// A state whose `Rc` counts the live copies and records the most seen while
/// two of them are compared.
#[derive(Clone)]
struct Retained(u64, Rc<Cell<usize>>);

impl Retained {
    /// Live copies, less the count held by the test itself.
    fn live(&self) -> usize {
        Rc::strong_count(&self.1) - 1
    }
}

impl PartialEq for Retained {
    fn eq(&self, other: &Self) -> bool {
        self.1.set(self.1.get().max(self.live()));
        self.0 == other.0
    }
}

/// A sequence that never repeats is still expanded in full, one evaluation per
/// round, and the detector keeps a constant number of its states: the mark and
/// the current state, and the round's result while it is compared.
#[test]
fn a_nonrepeating_state_is_expanded_with_constant_retention() {
    const ROUNDS: u64 = 100_000;
    let comparing = Rc::new(Cell::new(0_usize));
    let (evaluated, between) = (Cell::new(0_u64), Cell::new(0_usize));
    let round = |state: &Retained| {
        evaluated.set(evaluated.get() + 1);
        between.set(between.get().max(state.live()));
        let cost = Cost {
            steps: state.0 % 7,
            bytes: state.0,
        };
        Some((cost, Retained(state.0 + 1, Rc::clone(&state.1))))
    };
    let (cost, last) = charge_rounds(Retained(0, Rc::clone(&comparing)), ROUNDS, round).unwrap();
    assert_eq!(evaluated.get(), ROUNDS);
    assert_eq!((between.get(), comparing.get()), (2, 3));
    let (expected, state) = direct(Retained(0, Rc::clone(&comparing)), ROUNDS, round).unwrap();
    assert_eq!((cost.steps, cost.bytes), expected);
    assert_eq!(last.0, state.0);
}

/// `warm` grows for three rounds, then stays full; `a`, `b` and `c` rotate.
/// The abstract states are therefore a prefix of three and a cycle of three,
/// and the concatenation makes each round of the cycle cost a different amount.
const ROTATE: &str = "package cost.rotate@1;
type State = {
  warm: List<U64, max=3>,
  a: List<U64, max=8>, b: List<U64, max=8>, c: List<U64, max=8>
};
fn work(xs: List<U64, max=8>) -> U64 { return listLen(listConcat(xs, xs)); }
fn step(s: State) -> State {
  let size = work(s.a);
  return if listLen(s.warm) < 3u64
    then { warm: listAppend(s.warm, size), a: s.b, b: s.c, c: s.a }
    else { warm: s.warm, a: s.b, b: s.c, c: s.a };
}
type In = { n: U64 };
type Out = { n: U64 };
intent run(input: In) returns Out profile p.read basis none budget <= p.b {
  let initial: State = { warm: [], a: [1u64], b: [1u64, 2u64], c: [1u64, 2u64, 3u64, 4u64] };
  let final = fold(initial, step, 1u64);
  return { n: listLen(final.a) };
}";

const STEP: &str = "cost.rotate@1.step";

fn rotate() -> CoreModule {
    let limit = u64::MAX / 4;
    compile_to_core(
        &parse_module(ROTATE).expect("fixture parses"),
        &CompilerContext::new()
            .with_core_cost_schedule(CoreCostSchedule::SharedReads)
            .with_operation_profile("p.read", "continuum.profile.read-only/v1")
            .with_budget(
                "p.b",
                CoreBudget {
                    max_steps: limit,
                    max_allocated_bytes: limit,
                    max_output_bytes: limit,
                },
            ),
    )
    .expect("fixture compiles")
}

/// A fresh meter that is already inside `occupied` calls.
fn meter(core: &CoreModule, occupied: usize) -> Meter<'_> {
    Meter {
        effect_costs: &[],
        costliest: None,
        costliest_known: false,
        shared: true,
        effect_body: false,
        core,
        facts: &[],
        visiting: vec![""; occupied],
        cached: BTreeMap::new(),
        reach_env: BTreeMap::new(),
        reach_cache: BTreeMap::new(),
        type_shapes: TypeShapes::default(),
    }
}

fn start() -> Reach {
    [("warm", 0), ("a", 1), ("b", 2), ("c", 4)]
        .into_iter()
        .map(|(field, length)| (vec![field.to_owned()], length))
        .collect()
}

fn fold(core: &CoreModule, occupied: usize, bound: u64) -> Outcome<Reach> {
    meter(core, occupied)
        .fold_reach(start(), STEP, bound)
        .map(|(cost, state)| ((cost.steps, cost.bytes), state))
}

fn expanded(core: &CoreModule, occupied: usize, bound: u64) -> Outcome<Reach> {
    let mut meter = meter(core, occupied);
    direct(start(), bound, |state| meter.fold_round(STEP, state))
}

#[test]
fn a_compiled_fold_over_rotating_lists_agrees_with_direct_expansion() {
    let core = rotate();
    for bound in 0..=40 {
        let expected = expanded(&core, 0, bound);
        assert!(expected.is_some());
        assert_eq!(fold(&core, 0, bound), expected, "bound {bound}");
    }
    // The fixture is what it claims: unequal charges, prefix 3, period 3.
    let total = |bound| expanded(&core, 0, bound).unwrap();
    let charge = |round| total(round + 1).0 .1 - total(round).0 .1;
    assert_ne!(charge(3), charge(4));
    assert_ne!(charge(4), charge(5));
    assert_ne!(charge(3), charge(5));
    assert_eq!(total(3).1, total(6).1);
    assert_ne!(total(2).1, total(5).1);
}

#[test]
fn a_compiled_fold_over_rotating_lists_is_evaluated_independently_of_the_bound() {
    let core = rotate();
    // Prefix 3, period 3: 3 rounds, 333,333,333,332 laps and 1 more round.
    let bound = 1_000_000_000_000;
    let at = |bound| expanded(&core, 0, bound).unwrap();
    let (prefix, lap, end) = (at(3).0, at(6).0, at(4));
    let laps = 333_333_333_332;
    let expected = (
        (
            end.0 .0 + laps * (lap.0 - prefix.0),
            end.0 .1 + laps * (lap.1 - prefix.1),
        ),
        end.1,
    );
    let mut meter = meter(&core, 0);
    let mut evaluated = 0;
    let outcome = optimized(start(), bound, |state| {
        evaluated += 1;
        assert!(evaluated <= 14, "evaluated more than 14 rounds");
        meter.fold_round(STEP, state)
    });
    assert_eq!(outcome, Some(expected));
    // Every round costs more than one step, so this many overflow.
    assert_eq!(fold(&core, 0, u64::MAX), None);
}

/// The step calls one helper, so it needs two free levels of the 128.
#[test]
fn the_call_depth_limit_is_the_one_direct_expansion_meets() {
    let core = rotate();
    for occupied in 125..=128 {
        for bound in [0, 1, 2, 5, 6, 7, 40] {
            let outcome = fold(&core, occupied, bound);
            assert_eq!(
                outcome,
                expanded(&core, occupied, bound),
                "occupied {occupied}, bound {bound}"
            );
            assert_eq!(
                outcome.is_some(),
                bound == 0 || occupied <= 126,
                "occupied {occupied}, bound {bound}"
            );
        }
    }
}

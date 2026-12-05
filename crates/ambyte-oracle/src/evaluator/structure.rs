//! This module owns the structured steps of the core: instantiating regions, branches, loops and calls,
//! and the free joins that wait for their sub-region results.

use super::{Binding, Core, Env, Inst, InstId, Join, State};
use crate::fault::{self, Fault};
use crate::ir::{Op, Region, Site, Step, Value};
use crate::observation::{Identity, Violation};
use crate::ports::{Basis, Intrinsics};
use crate::profile::Profile;

impl<'p, B: Basis, I: Intrinsics> Core<'p, '_, B, I> {
    /// Create the instances of one region; return the binding of its result.
    ///
    /// The result follows every step of the region, so it is gated by all of the region's guards: after a
    /// guard that failed or is inactive the region has no result, even if the result was bound before it.
    pub(super) fn instantiate(
        &mut self,
        region: &'p Region,
        mut env: Env,
        path: &[Site],
        iters: &[u32],
        entry: &[InstId],
    ) -> Result<Binding, Violation> {
        let keep = fault::active(Fault::DemandDriven).then(|| fault::demanded(region));
        let mut guards = entry.to_vec();
        for step in &region.steps {
            if keep.as_ref().is_some_and(|k| !k.contains(&step.site)) {
                continue;
            }
            let inputs = step
                .op
                .inputs()
                .into_iter()
                .map(|n| lookup(&env, n))
                .collect::<Result<Vec<_>, _>>()?;
            let id = Identity {
                path: path.to_vec(),
                site: step.site,
                iters: iters.to_vec(),
            };
            let structured = matches!(step.op, Op::If(..) | Op::Loop { .. });
            let inst_env = if structured { env.clone() } else { Env::new() };
            self.insts.push(Inst {
                step,
                id,
                inputs,
                guards: guards.clone(),
                env: inst_env,
                state: State::Pending,
                join: None,
                round: false,
                handle: false,
            });
            let me = self.insts.len().saturating_sub(1);
            if step.op.binds_name() {
                env.insert(step.name.clone(), Binding::Inst(me));
            } else {
                guards.push(me);
            }
        }
        let result = match &region.result {
            Some(name) => lookup(&env, name)?,
            None => Binding::Bound(Value::Unit),
        };
        Ok(if guards.is_empty() {
            result
        } else {
            Binding::Gated(Box::new(result), guards)
        })
    }

    pub(super) fn expand_loop(
        &mut self,
        i: InstId,
        step: &'p Step,
        args: &[Value],
    ) -> Result<(), Violation> {
        let Op::Loop {
            rounds,
            index,
            body,
            fold,
        } = &step.op
        else {
            return Ok(());
        };
        let init = args.first().cloned();
        self.expand(i, |core, env, path, iters| {
            // A fold's initial value is held once, by a settled handle the rounds refer to (issue #468).
            let mut prev = match (fold, init) {
                (Some(_), Some(v)) => {
                    core.insts.push(Inst {
                        step,
                        id: Identity {
                            path: path.to_vec(),
                            site: step.site,
                            iters: iters.to_vec(),
                        },
                        inputs: Vec::new(),
                        guards: Vec::new(),
                        env: Env::new(),
                        state: State::Done(Value::Unit),
                        join: Some(Join {
                            results: vec![Binding::Bound(v)],
                            collect: false,
                        }),
                        round: false,
                        handle: true,
                    });
                    Some(Binding::Inst(core.insts.len().saturating_sub(1)))
                }
                (_, v) => v.map(Binding::Bound),
            };
            let mut results = Vec::new();
            for round in 0..*rounds {
                let mut e = env.clone();
                e.insert(index.clone(), Binding::Bound(Value::U64(u64::from(round))));
                if let (Some(f), Some(p)) = (fold, &prev) {
                    e.insert(f.acc.clone(), p.clone());
                }
                let it: Vec<u32> = iters
                    .iter()
                    .copied()
                    .chain(std::iter::once(round))
                    .collect();
                let inputs = match (fold, &prev) {
                    (Some(_), Some(p)) if round > 0 => vec![p.clone()],
                    _ => Vec::new(),
                };
                core.insts.push(Inst {
                    step,
                    id: Identity {
                        path: path.to_vec(),
                        site: step.site,
                        iters: it.clone(),
                    },
                    inputs,
                    guards: Vec::new(),
                    env: Env::new(),
                    state: State::Pending,
                    join: None,
                    round: true,
                    handle: false,
                });
                let entry = core.insts.len().saturating_sub(1);
                let r = core.instantiate(body, e, path, &it, &[entry])?;
                if fold.is_some() {
                    // A fold round's result is wrapped in the gates of every round before it. The next round
                    // refers to it through a free handle that resolves it once, instead of a copy of the whole
                    // chain (issue #468). The handle is blocked when the result has no value, so a later round
                    // is still not entered. The core settles handles itself; the schedule never sees one.
                    core.insts.push(Inst {
                        step,
                        id: Identity {
                            path: path.to_vec(),
                            site: step.site,
                            iters: it,
                        },
                        inputs: Vec::new(),
                        guards: Vec::new(),
                        env: Env::new(),
                        state: State::Pending,
                        join: Some(Join {
                            results: vec![r],
                            collect: false,
                        }),
                        round: false,
                        handle: true,
                    });
                    prev = Some(Binding::Inst(core.insts.len().saturating_sub(1)));
                } else {
                    results.push(r);
                }
            }
            match fold {
                Some(_) => Ok((prev.into_iter().collect(), false)),
                None => Ok((results, true)),
            }
        })
    }

    pub(super) fn call(
        &mut self,
        i: InstId,
        step: &'p Step,
        args: &[Value],
    ) -> Result<(), Violation> {
        let Op::Call(function, _) = &step.op else {
            return Ok(());
        };
        // Section 3.4: a `Unit` or `List` call argument is a violation. Under the typed-atom profile a `Bytes`
        // value and a typed address are permitted arguments (rule P1, Table 1j of the specification); under
        // the first profile every non-scalar argument stays a violation, as it always has been.
        let refused = |a: &Value| match self.profile {
            Profile::TypedAtoms => matches!(a, Value::Unit | Value::List(_)),
            Profile::Effects => matches!(a, Value::Unit),
            Profile::First => a.ty().is_none(),
        };
        if args.iter().any(refused) {
            return Err(Violation::MalformedPlan(format!(
                "call argument at site {} is not a scalar",
                step.site.0
            )));
        }
        let env: Env = function
            .params
            .iter()
            .cloned()
            .zip(args.iter().cloned().map(Binding::Bound))
            .collect();
        let path = self
            .insts
            .get(i)
            .map(|x| {
                x.id.path
                    .iter()
                    .copied()
                    .chain(std::iter::once(step.site))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let iters = self
            .insts
            .get(i)
            .map(|x| x.id.iters.clone())
            .unwrap_or_default();
        let r = self.instantiate(&function.body, env, &path, &iters, &[])?;
        self.await_results(i, vec![r], false);
        Ok(())
    }

    /// Expand a branch or loop: instantiate its sub-regions with its captured environment, then await them.
    pub(super) fn expand(
        &mut self,
        i: InstId,
        build: impl FnOnce(&mut Self, Env, &[Site], &[u32]) -> Result<(Vec<Binding>, bool), Violation>,
    ) -> Result<(), Violation> {
        let Some(x) = self.insts.get(i) else {
            return Ok(());
        };
        let (env, path, iters) = (x.env.clone(), x.id.path.clone(), x.id.iters.clone());
        let (results, collect) = build(self, env, &path, &iters)?;
        self.await_results(i, results, collect);
        Ok(())
    }

    /// Make a structured step wait for sub-region results; the join is free. Fires at once if nothing waits.
    pub(super) fn await_results(&mut self, i: InstId, results: Vec<Binding>, collect: bool) {
        if let Some(x) = self.insts.get_mut(i) {
            x.join = Some(Join { results, collect });
        }
    }
}

pub(super) fn lookup(env: &Env, name: &str) -> Result<Binding, Violation> {
    env.get(name)
        .cloned()
        .ok_or_else(|| Violation::MalformedPlan(format!("unbound name {name}")))
}

#[cfg(test)]
mod tests {
    //! Issue ambyte-lang/ambyte#468: a fold's rounds refer to the previous round's result through a stable
    //! handle, so what the evaluator retains grows linearly with the number of rounds, and the schedule sees
    //! the same dispatches as before.

    use super::super::{Binding, Core, Env, State};
    use crate::fault::{self, Fault};
    use crate::harness::{MemoryBasis, MemoryIntrinsics};
    use crate::ir::{CmpOp, Fold, Op, Region, Value};
    use crate::observation::{Outcome, Violation};
    use crate::ports::BasisId;
    use crate::profile::Profile;
    use crate::schedule::{Pick, Schedule, Standard};
    use crate::tariff::Tariff;
    use crate::tests::{n, region, step};

    /// The stated memory budget: binding nodes retained per fold round. Each round holds an entry, a handle
    /// and a gated result of two or three nodes, so a constant of 8 leaves room without admitting growth.
    const NODES_PER_ROUND: usize = 8;

    fn fold(rounds: u32, init: &str, body: Region) -> Op {
        Op::Loop {
            rounds,
            index: n("i"),
            body,
            fold: Some(Fold {
                acc: n("acc"),
                init: n(init),
            }),
        }
    }

    /// `zero = init; r = fold rounds from zero { acc }`.
    fn identity_fold(rounds: u32, init: Value) -> Region {
        region(
            vec![
                step(1, "zero", Op::Const(init)),
                step(
                    2,
                    "r",
                    fold(rounds, "zero", region(Vec::new(), Some("acc"))),
                ),
            ],
            Some("r"),
        )
    }

    /// Run `body` from a fresh core; return the outcome, the charge and the core's retained instances.
    fn run(
        body: &Region,
        schedule: &mut impl Schedule,
        inspect: impl FnOnce(&[super::super::Inst<'_>]),
    ) -> (Result<Outcome, Violation>, u64) {
        let basis = MemoryBasis::new(BasisId(1), std::collections::BTreeMap::new());
        let tariff = Tariff::oracle_v1();
        let mut core = Core {
            profile: Profile::First,
            basis: &basis,
            intrinsics: &MemoryIntrinsics,
            tariff: &tariff,
            insts: Vec::new(),
            charge: 0,
            failures: Vec::new(),
            reads: Vec::new(),
            proposal: Vec::new(),
        };
        let outcome = core.run(body, Env::new(), schedule, u64::MAX);
        inspect(&core.insts);
        (outcome, core.charge)
    }

    fn nodes(b: &Binding) -> usize {
        match b {
            Binding::Inst(_) | Binding::Bound(_) => 1,
            Binding::Gated(inner, _) => 1 + nodes(inner),
        }
    }

    /// Payload bytes of a value: its `Bytes` and `Text`-free contents, 8 for every scalar.
    fn payload(v: &Value) -> usize {
        match v {
            Value::Bytes(b) => b.len(),
            Value::List(items) => items.iter().map(payload).sum(),
            _ => 8,
        }
    }

    fn bound_payload(b: &Binding) -> usize {
        match b {
            Binding::Inst(_) => 0,
            Binding::Bound(v) => payload(v),
            Binding::Gated(inner, _) => bound_payload(inner),
        }
    }

    fn bindings<'a>(insts: &'a [super::super::Inst<'_>]) -> impl Iterator<Item = &'a Binding> {
        insts.iter().flat_map(|x| {
            x.inputs
                .iter()
                .chain(x.env.values())
                .chain(x.join.iter().flat_map(|j| j.results.iter()))
        })
    }

    #[test]
    fn identity_fold_retains_bindings_linear_in_rounds() {
        // The smaller size fails first when retention is quadratic, before the larger one is built.
        for rounds in [1_000_u32, 10_000] {
            let mut retained = 0;
            let (outcome, _) = run(
                &identity_fold(rounds, Value::U64(7)),
                &mut Standard::Source,
                |insts| retained = bindings(insts).map(nodes).sum(),
            );
            assert_eq!(
                outcome,
                Ok(Outcome::Value(Value::U64(7))),
                "{rounds} rounds"
            );
            let budget = NODES_PER_ROUND * rounds as usize;
            assert!(
                retained <= budget,
                "{rounds} rounds retain {retained} binding nodes, over the budget of {budget}"
            );
        }
    }

    #[test]
    fn identity_fold_of_a_large_value_retains_it_a_bounded_number_of_times() {
        // Budget: the 1,000-byte value at most four times (the constant, the initial handle, the loop's
        // result and the run's answer), plus 64 bytes of scalars per round. One copy per round is 1,000,000.
        let (rounds, size) = (1_000_u32, 1_000_usize);
        let value = Value::Bytes(vec![0xAB; size]);
        let mut retained = 0;
        let (outcome, _) = run(
            &identity_fold(rounds, value.clone()),
            &mut Standard::Source,
            |insts| {
                let states: usize = insts
                    .iter()
                    .map(|x| match &x.state {
                        State::Done(v) => payload(v),
                        _ => 0,
                    })
                    .sum();
                retained = states + bindings(insts).map(bound_payload).sum::<usize>();
            },
        );
        assert_eq!(outcome, Ok(Outcome::Value(value)));
        let budget = 4 * size + 64 * rounds as usize;
        assert!(
            retained <= budget,
            "retained {retained} payload bytes, over the budget of {budget}"
        );
    }

    #[test]
    fn zero_round_fold_keeps_the_initial_value() {
        let (outcome, _) = run(
            &identity_fold(0, Value::U64(7)),
            &mut Standard::Source,
            |_| {},
        );
        assert_eq!(outcome, Ok(Outcome::Value(Value::U64(7))));
    }

    /// A schedule that varies its picks, stops once a failure is recorded, and records what it was offered.
    struct Tracing(Vec<(usize, usize)>);

    impl Schedule for Tracing {
        fn pick(&mut self, ready: usize, failures: usize) -> Pick {
            self.0.push((ready, failures));
            if failures > 0 {
                return Pick::Stop;
            }
            // Canonical order puts the fold before `boom`: run nine picks from the front, then the back.
            Pick::Index(if self.0.len() <= 9 {
                0
            } else {
                ready.saturating_sub(1)
            })
        }
    }

    /// `zero = 7; one = 1; r = fold 3 from zero { c = i < one; t = if c { acc } else { acc }; t };
    /// boom = fail x`: a fold with a nested branch and a competing step that fails.
    fn fold_beside_a_failure() -> Region {
        let arm = || region(Vec::new(), Some("acc"));
        let body = region(
            vec![
                step(4, "c", Op::Cmp(CmpOp::Lt, n("i"), n("one"))),
                step(5, "t", Op::If(n("c"), arm(), arm())),
            ],
            Some("t"),
        );
        region(
            vec![
                step(1, "zero", Op::Const(Value::U64(7))),
                step(2, "one", Op::Const(Value::U64(1))),
                step(3, "r", fold(3, "zero", body)),
                step(6, "boom", Op::Fail(n("x"))),
            ],
            Some("r"),
        )
    }

    #[test]
    fn fold_handles_leave_the_schedule_trace_unchanged() {
        // Oracle: each expected trace, outcome and charge was recorded by running this test on the evaluator
        // before handles existed (origin/main at 186b5861), where a round referred to the gate chain itself.
        let body = fold_beside_a_failure();
        for (fault, want_trace, want) in expected() {
            let mut schedule = Tracing(Vec::new());
            let got = match fault {
                Some(f) => fault::with_fault(f, || run(&body, &mut schedule, |_| {})),
                None => run(&body, &mut schedule, |_| {}),
            };
            assert_eq!(schedule.0, want_trace, "trace under {fault:?}");
            assert_eq!(format!("{got:?}"), want, "observation under {fault:?}");
        }
    }

    type Case = (Option<Fault>, Vec<(usize, usize)>, &'static str);

    fn expected() -> Vec<Case> {
        let front = vec![(3, 0), (3, 0)];
        let fold = |k: usize, ready: usize| std::iter::repeat_n((ready, 0), k);
        let tail = |k: usize| std::iter::repeat_n((1, 1), k);
        vec![
            (
                None,
                front.iter().copied().chain(fold(8, 2)).chain(tail(7)).collect(),
                "(Ok(Failures([Occurrence { id: Identity { path: [], site: Site(6), iters: [] }, code: Declared(\"x\") }])), 18)",
            ),
            (
                Some(Fault::ChargePhysical),
                front.iter().copied().chain(fold(8, 2)).chain(tail(1)).collect(),
                "(Ok(Failures([Occurrence { id: Identity { path: [], site: Site(6), iters: [] }, code: Declared(\"x\") }])), 11)",
            ),
            (
                Some(Fault::CancelSiblings),
                front.iter().copied().chain(fold(8, 2)).collect(),
                "(Ok(Failures([Occurrence { id: Identity { path: [], site: Site(6), iters: [] }, code: Declared(\"x\") }])), 11)",
            ),
            (
                Some(Fault::DemandDriven),
                vec![(2, 0), (2, 0)].into_iter().chain(fold(14, 1)).collect(),
                "(Ok(Value(U64(7))), 17)",
            ),
        ]
    }
}

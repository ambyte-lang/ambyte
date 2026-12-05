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
            let mut prev = init.map(Binding::Bound);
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
    //! handle, so the bindings the evaluator retains grow linearly with the number of rounds.

    use super::super::{Binding, Core, Env};
    use crate::harness::{MemoryBasis, MemoryIntrinsics};
    use crate::ir::{Fold, Op, Value};
    use crate::ports::BasisId;
    use crate::profile::Profile;
    use crate::schedule::Standard;
    use crate::tariff::Tariff;
    use crate::tests::{n, region, step};

    /// The stated memory budget: binding nodes retained per fold round. Each round holds an entry, a handle
    /// and a gated result of two or three nodes, so a constant of 8 leaves room without admitting growth.
    const NODES_PER_ROUND: usize = 8;

    fn nodes(b: &Binding) -> usize {
        match b {
            Binding::Inst(_) | Binding::Bound(_) => 1,
            Binding::Gated(inner, _) => 1 + nodes(inner),
        }
    }

    /// Run `zero = 7; r = fold rounds from zero { acc }` and return its result and the retained nodes.
    fn identity_fold(rounds: u32) -> (Option<Value>, usize) {
        let lp = Op::Loop {
            rounds,
            index: n("i"),
            body: region(Vec::new(), Some("acc")),
            fold: Some(Fold {
                acc: n("acc"),
                init: n("zero"),
            }),
        };
        let body = region(
            vec![step(1, "zero", Op::Const(Value::U64(7))), step(2, "r", lp)],
            Some("r"),
        );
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
        let value = match core.run(&body, Env::new(), &mut Standard::Source, u64::MAX) {
            Ok(crate::observation::Outcome::Value(v)) => Some(v),
            _ => None,
        };
        let retained = core
            .insts
            .iter()
            .flat_map(|x| {
                x.inputs
                    .iter()
                    .chain(x.env.values())
                    .chain(x.join.iter().flat_map(|j| j.results.iter()))
            })
            .map(nodes)
            .sum();
        (value, retained)
    }

    #[test]
    fn identity_fold_retains_bindings_linear_in_rounds() {
        // The smaller size fails first when retention is quadratic, before the larger one is built.
        for rounds in [1_000_u32, 10_000] {
            let (value, retained) = identity_fold(rounds);
            assert_eq!(
                value,
                Some(Value::U64(7)),
                "{rounds} rounds keep the initial value"
            );
            let budget = NODES_PER_ROUND * rounds as usize;
            assert!(
                retained <= budget,
                "{rounds} rounds retain {retained} binding nodes, over the budget of {budget}"
            );
        }
    }

    /// A schedule that picks the first ready instance and counts its picks.
    struct Counting(usize);

    impl crate::schedule::Schedule for Counting {
        fn pick(&mut self, _ready: usize, _failures: usize) -> crate::schedule::Pick {
            self.0 += 1;
            crate::schedule::Pick::Index(0)
        }
    }

    #[test]
    fn fold_handles_are_not_dispatched_by_the_schedule() {
        // Oracle, by hand: `zero`, the loop, round 0's entry, round 1's entry and the loop's join are the
        // five dispatches of a two-round identity fold before this change. A handle the schedule could pick
        // would shift every later pick, and with it what a stopping schedule leaves unrun under a fault.
        let lp = Op::Loop {
            rounds: 2,
            index: n("i"),
            body: region(Vec::new(), Some("acc")),
            fold: Some(Fold {
                acc: n("acc"),
                init: n("zero"),
            }),
        };
        let body = region(
            vec![step(1, "zero", Op::Const(Value::U64(7))), step(2, "r", lp)],
            Some("r"),
        );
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
        let mut schedule = Counting(0);
        let outcome = core.run(&body, Env::new(), &mut schedule, u64::MAX);
        assert_eq!(
            outcome,
            Ok(crate::observation::Outcome::Value(Value::U64(7)))
        );
        assert_eq!(
            schedule.0, 5,
            "the schedule dispatched {} instances",
            schedule.0
        );
    }

    #[test]
    fn zero_round_fold_keeps_the_initial_value() {
        assert_eq!(identity_fold(0).0, Some(Value::U64(7)));
    }
}

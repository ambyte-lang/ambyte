//! This module owns the schedule-driven evaluation core (A1 to A6, F1 to F5, C3, C7).
//!
//! Every step occurrence is an instance with an identity. An instance is ready when each data, control and
//! effect input, or each awaited sub-region result, is final. The schedule picks one ready instance at a time.
//! An instance whose input did not produce a value becomes blocked: inactive, uncharged, not a failure (A2,
//! A3). Every other instance runs to a value or a failure and is charged its tariff price (A4, A5, C3). A
//! schedule's request to stop is ignored (A6). The meter, failures, reads and proposal are core-owned.

use std::collections::BTreeMap;

use crate::context::{AdmittedContext, Invocation};
use crate::fault::{self, Fault};
use crate::ir::{Op, Program, Region, Site, Step, Value};
use crate::observation::{
    Effect, FailureCode, Identity, Observation, Occurrence, Outcome, ReadDep, Violation,
};
use crate::ports::{Basis, Intrinsic, Intrinsics, SlotRead};
use crate::schedule::{Pick, Schedule};
use crate::static_bound::{needed_capabilities, primitive};
use crate::tariff::Tariff;

type InstId = usize;

#[derive(Clone, Debug)]
enum Binding {
    Inst(InstId),
    Bound(Value),
}

type Env = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq)]
enum State {
    Pending,
    Done(Value),
    Failed,
    Blocked,
}

struct Join {
    results: Vec<Binding>,
    collect: bool,
}

struct Inst<'p> {
    step: &'p Step,
    id: Identity,
    inputs: Vec<Binding>,
    guards: Vec<InstId>,
    env: Env,
    state: State,
    join: Option<Join>,
}

/// Evaluate a plan for one invocation against one pinned basis under a schedule.
///
/// The result is the whole observation. An admission fact that does not hold (an ungranted capability, a
/// basis other than the one the invocation names, a broken static bound) is an invariant violation (F5),
/// reported alone with the charge reached and no proposal or reads. Does not intentionally panic.
pub fn evaluate(
    plan: &Program,
    invocation: &Invocation,
    context: &AdmittedContext,
    basis: &impl Basis,
    intrinsics: &impl Intrinsics,
    schedule: &mut impl Schedule,
) -> Observation {
    let violation = |v| Observation::new(Outcome::Violation(v), Vec::new(), Vec::new(), 0);
    if let Some(cap) = needed_capabilities(plan).difference(context.grant()).next() {
        return violation(Violation::CapabilityNotGranted(*cap));
    }
    if basis.id() != invocation.basis {
        return violation(Violation::BasisMismatch);
    }
    let regrouped;
    let body = if fault::active(Fault::Regroup) {
        regrouped = fault::regroup(&plan.body);
        &regrouped
    } else {
        &plan.body
    };
    let mut env = Env::new();
    for p in &plan.params {
        let Some(v) = invocation.args.get(p) else {
            return violation(Violation::MalformedPlan(format!("missing argument {p}")));
        };
        env.insert(p.clone(), Binding::Bound(v.clone()));
    }
    let mut core = Core {
        basis,
        intrinsics,
        tariff: context.tariff(),
        insts: Vec::new(),
        charge: 0,
        failures: Vec::new(),
        reads: Vec::new(),
        proposal: Vec::new(),
    };
    let outcome = core.run(body, env, schedule, context.static_bound());
    match outcome {
        Ok(outcome) => Observation::new(outcome, core.proposal, core.reads, core.charge),
        Err(v) => Observation::new(Outcome::Violation(v), Vec::new(), Vec::new(), core.charge),
    }
}

struct Core<'p, 'a, B, I> {
    basis: &'a B,
    intrinsics: &'a I,
    tariff: &'a Tariff,
    insts: Vec<Inst<'p>>,
    charge: u64,
    failures: Vec<Occurrence>,
    reads: Vec<ReadDep>,
    proposal: Vec<Effect>,
}

impl<'p, B: Basis, I: Intrinsics> Core<'p, '_, B, I> {
    fn run(
        &mut self,
        body: &'p Region,
        env: Env,
        schedule: &mut impl Schedule,
        bound: u64,
    ) -> Result<Outcome, Violation> {
        let result = self.instantiate(body, env, &[], &[])?;
        loop {
            let ready = self.ready();
            if ready.is_empty() {
                break;
            }
            let index = match schedule.pick(ready.len(), self.failures.len()) {
                Pick::Stop if fault::active(Fault::ChargePhysical) => break,
                Pick::Stop => 0,
                Pick::Index(i) => i % ready.len(),
            };
            self.fire(ready.get(index).copied().unwrap_or(0))?;
            if fault::active(Fault::CancelSiblings) && !self.failures.is_empty() {
                self.insts
                    .iter_mut()
                    .filter(|i| i.state == State::Pending)
                    .for_each(|i| i.state = State::Blocked);
            }
        }
        if self.charge > bound {
            return Err(Violation::ChargeExceedsBound {
                charge: self.charge,
                bound,
            });
        }
        if !self.failures.is_empty() {
            let mut failures = std::mem::take(&mut self.failures);
            failures.sort_by(|a, b| a.id.cmp(&b.id));
            return Ok(Outcome::Failures(failures));
        }
        if self.insts.iter().any(|i| i.state == State::Pending) {
            return Err(Violation::MalformedPlan(
                "steps never became ready".to_owned(),
            ));
        }
        self.value(&result)
            .map(Outcome::Value)
            .ok_or_else(|| Violation::MalformedPlan("result has no value".to_owned()))
    }

    /// Create the instances of one region; return the binding of its result.
    fn instantiate(
        &mut self,
        region: &'p Region,
        mut env: Env,
        path: &[Site],
        iters: &[u32],
    ) -> Result<Binding, Violation> {
        let keep = fault::active(Fault::DemandDriven).then(|| fault::demanded(region));
        let mut guards = Vec::new();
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
            });
            let me = self.insts.len().saturating_sub(1);
            if matches!(step.op, Op::Require(_)) {
                guards.push(me);
            } else {
                env.insert(step.name.clone(), Binding::Inst(me));
            }
        }
        match &region.result {
            Some(name) => lookup(&env, name),
            None => Ok(Binding::Bound(Value::Unit)),
        }
    }

    fn is_final(&self, b: &Binding) -> bool {
        match b {
            Binding::Bound(_) => true,
            Binding::Inst(i) => self
                .insts
                .get(*i)
                .is_some_and(|x| x.state != State::Pending),
        }
    }

    fn value(&self, b: &Binding) -> Option<Value> {
        match b {
            Binding::Bound(v) => Some(v.clone()),
            Binding::Inst(i) => match self.insts.get(*i).map(|x| &x.state) {
                Some(State::Done(v)) => Some(v.clone()),
                _ => None,
            },
        }
    }

    /// Ready instances, in canonical identity order.
    fn ready(&self) -> Vec<InstId> {
        let mut out: Vec<InstId> = (0..self.insts.len())
            .filter(|i| {
                self.insts.get(*i).is_some_and(|x| {
                    let awaited = x.join.as_ref().map_or(&x.inputs, |j| &j.results);
                    x.state == State::Pending
                        && awaited.iter().all(|b| self.is_final(b))
                        && x.guards.iter().all(|g| self.is_final(&Binding::Inst(*g)))
                })
            })
            .collect();
        out.sort_by(|a, b| {
            self.insts
                .get(*a)
                .map(|x| &x.id)
                .cmp(&self.insts.get(*b).map(|x| &x.id))
        });
        out
    }

    fn set(&mut self, i: InstId, state: State) {
        if let Some(x) = self.insts.get_mut(i) {
            x.state = state;
        }
    }

    fn fire(&mut self, i: InstId) -> Result<(), Violation> {
        let Some(inst) = self.insts.get(i) else {
            return Ok(());
        };
        if let Some(join) = &inst.join {
            let values: Option<Vec<Value>> = join.results.iter().map(|b| self.value(b)).collect();
            let state = match values {
                Some(v) if join.collect => State::Done(Value::List(v)),
                Some(mut v) => State::Done(v.pop().unwrap_or(Value::Unit)),
                None => State::Blocked,
            };
            self.set(i, state);
            return Ok(());
        }
        let args: Option<Vec<Value>> = inst.inputs.iter().map(|b| self.value(b)).collect();
        let guards_passed = inst
            .guards
            .iter()
            .all(|g| self.value(&Binding::Inst(*g)).is_some());
        let (Some(args), true) = (args, guards_passed) else {
            self.set(i, State::Blocked); // A2, A3
            return Ok(());
        };
        let step = inst.step;
        let kind = primitive(&step.op);
        let price = self.tariff.price(kind).ok_or(Violation::Unpriced(kind))?;
        let times = if let Op::Loop { rounds, .. } = step.op {
            u64::from(rounds)
        } else {
            1
        };
        let cost = price.checked_mul(times).ok_or(Violation::ChargeOverflow)?;
        self.charge = self
            .charge
            .checked_add(cost)
            .ok_or(Violation::ChargeOverflow)?;
        self.execute(i, step, &args)
    }

    fn fail(&mut self, i: InstId, code: FailureCode) {
        if let Some(x) = self.insts.get(i) {
            self.failures.push(Occurrence {
                id: x.id.clone(),
                code,
            });
        }
        self.set(i, State::Failed);
    }

    fn execute(&mut self, i: InstId, step: &'p Step, args: &[Value]) -> Result<(), Violation> {
        let malformed = || Violation::MalformedPlan(format!("operands at site {}", step.site.0));
        let arg = |k: usize| args.get(k).ok_or_else(malformed);
        let result = match &step.op {
            Op::Const(v) => Ok(v.clone()),
            Op::Arith(op, ty, _, _) => self
                .intrinsics
                .apply(Intrinsic::Arith(*op, *ty), arg(0)?, arg(1)?)
                .map_err(FailureCode::from),
            Op::Cmp(op, _, _) => self
                .intrinsics
                .apply(Intrinsic::Cmp(*op), arg(0)?, arg(1)?)
                .map_err(FailureCode::from),
            Op::Fail(code) => Err(FailureCode::Declared(code.clone())),
            Op::Require(_) => match arg(0)? {
                Value::Bool(true) => Ok(Value::Bool(true)),
                Value::Bool(false) => Err(FailureCode::Require),
                _ => return Err(malformed()),
            },
            Op::If(_, then, orelse) => {
                let arm = match arg(0)? {
                    Value::Bool(true) => then,
                    Value::Bool(false) => orelse,
                    _ => return Err(malformed()),
                };
                return self.expand(i, |core, env, path, iters| {
                    Ok((vec![core.instantiate(arm, env, path, iters)?], false))
                });
            }
            Op::Loop { .. } => return self.expand_loop(i, step, args),
            Op::Call(..) => return self.call(i, step, args),
            Op::Read(..) | Op::Has(_) | Op::Write { .. } => self.slot_op(i, step, args)?,
        };
        match result {
            Ok(v) => self.set(i, State::Done(v)),
            Err(code) => self.fail(i, code),
        }
        Ok(())
    }

    fn expand_loop(&mut self, i: InstId, step: &'p Step, args: &[Value]) -> Result<(), Violation> {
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
                let r = core.instantiate(body, e, path, &it)?;
                prev = Some(r.clone());
                results.push(r);
            }
            match fold {
                Some(_) => Ok((prev.into_iter().collect(), false)),
                None => Ok((results, true)),
            }
        })
    }

    fn call(&mut self, i: InstId, step: &'p Step, args: &[Value]) -> Result<(), Violation> {
        let Op::Call(function, _) = &step.op else {
            return Ok(());
        };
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
        let r = self.instantiate(&function.body, env, &path, &iters)?;
        self.await_results(i, vec![r], false);
        Ok(())
    }

    /// Reads, absence checks and writes: the core renders the key and records the dependency or effect.
    fn slot_op(
        &mut self,
        i: InstId,
        step: &'p Step,
        args: &[Value],
    ) -> Result<Result<Value, FailureCode>, Violation> {
        let malformed = || Violation::MalformedPlan(format!("operands at site {}", step.site.0));
        Ok(match &step.op {
            Op::Read(key, ty) => {
                let k = crate::ir::render_key(key, args);
                match self.basis.read_slot(&k) {
                    SlotRead::Absent => {
                        self.reads.push(ReadDep::Absent(k));
                        Err(FailureCode::Missing)
                    }
                    SlotRead::Present(t, v) => {
                        self.reads.push(ReadDep::Slot(k));
                        if t == *ty {
                            Ok(v)
                        } else {
                            Err(FailureCode::WrongType)
                        }
                    }
                }
            }
            Op::Has(key) => {
                let k = crate::ir::render_key(key, args);
                let present = matches!(self.basis.read_slot(&k), SlotRead::Present(..));
                self.reads.push(if present {
                    ReadDep::Slot(k)
                } else {
                    ReadDep::Absent(k)
                });
                Ok(Value::Bool(present))
            }
            Op::Write { key, ty, .. } => {
                let refs = key
                    .iter()
                    .filter(|p| matches!(p, crate::ir::KeyPart::Ref(_)))
                    .count();
                let value = args.get(refs).ok_or_else(malformed)?.clone();
                if value.ty() != Some(*ty) {
                    return Err(malformed());
                }
                let id = self
                    .insts
                    .get(i)
                    .map(|x| x.id.clone())
                    .ok_or_else(malformed)?;
                self.proposal.push(Effect {
                    id,
                    target: crate::ir::render_key(key, args),
                    ty: *ty,
                    value: value.clone(),
                });
                Ok(value)
            }
            _ => return Err(malformed()),
        })
    }

    /// Expand a branch or loop: instantiate its sub-regions with its captured environment, then await them.
    fn expand(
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
    fn await_results(&mut self, i: InstId, results: Vec<Binding>, collect: bool) {
        if let Some(x) = self.insts.get_mut(i) {
            x.join = Some(Join { results, collect });
        }
    }
}

fn lookup(env: &Env, name: &str) -> Result<Binding, Violation> {
    env.get(name)
        .cloned()
        .ok_or_else(|| Violation::MalformedPlan(format!("unbound name {name}")))
}

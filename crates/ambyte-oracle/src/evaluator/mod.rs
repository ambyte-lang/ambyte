//! This module owns the schedule-driven evaluation core (A1 to A6, F1 to F5, C3, C7).
//!
//! Every step occurrence is an instance with an identity. An instance is ready when each data, control and
//! effect input, or each awaited sub-region result, is final. The schedule picks one ready instance at a time.
//! An instance whose input did not produce a value becomes blocked: inactive, uncharged, not a failure (A2,
//! A3). The result of a region is such an input: it has a value only if every guard of the region passed,
//! wherever in the region the result was bound. Every other instance runs to a value or a failure and is charged its tariff price (A4, A5, C3). A
//! schedule's request to stop is ignored (A6). The meter, failures, reads and proposal are core-owned.

use std::collections::BTreeMap;

mod atoms;
mod slots;
mod structure;
mod wellformed;

use crate::context::{AdmittedContext, Invocation};
use crate::fault::{self, Fault};
use crate::ir::{Op, Program, Region, Step, Value};
use crate::observation::{
    Effect, FailureCode, Identity, Observation, Occurrence, Outcome, ReadDep, Violation,
};
use crate::ports::{Basis, Intrinsic, Intrinsics};
use crate::profile::{construct_in_plan, construct_in_values, record_in_value, Construct, Profile};
use crate::schedule::{Pick, Schedule};
use crate::static_bound::{needed_capabilities, primitive};
use crate::tariff::Tariff;

type InstId = usize;

#[derive(Clone, Debug)]
enum Binding {
    Inst(InstId),
    Bound(Value),
    /// The result of a region that has guards: the inner binding, available only if every guard passed.
    Gated(Box<Binding>, Vec<InstId>),
}

type Env = BTreeMap<String, Binding>;

#[derive(Clone, Debug, PartialEq)]
enum State {
    Pending,
    Done(Value),
    Failed,
    Blocked,
    /// A root violation, or an instance that awaited one: final, valueless, never charged (Section 4.3,
    /// F*). Ruling of 2026-12-05 (ambyte-lang/ambyte#474).
    Violated,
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
    /// The entry of one loop round: charged one round event when it fires, and a guard of every step of its
    /// round. A fold round after round 0 consumes the previous round's result, so it is entered only if that
    /// result is done (owner ruling 2026-11-29, decision 3).
    round: bool,
    /// A fold round's result handle (issue #468): a free join the core settles as soon as the round's result
    /// is final, outside the schedule, so it changes no dispatch a schedule sees.
    handle: bool,
}

/// Evaluate a plan for one invocation against one pinned basis under a schedule.
///
/// The result is the whole observation. An admission fact that does not hold (an ungranted capability, a
/// basis other than the one the invocation names, a broken static bound, a malformed plan) is an invariant
/// violation (F5), reported alone with no proposal or reads. A broken bound reports the charge of the
/// complete run; every other violation reports a charge of 0. Does not intentionally panic.
pub fn evaluate(
    plan: &Program,
    invocation: &Invocation,
    context: &AdmittedContext,
    basis: &impl Basis,
    intrinsics: &impl Intrinsics,
    schedule: &mut impl Schedule,
) -> Observation {
    let first = |v| {
        Observation::new(
            Profile::First,
            Outcome::Violation(v),
            Vec::new(),
            Vec::new(),
            0,
        )
    };
    let profile = match Profile::of(context.semantic_versions()) {
        Ok(profile) => profile,
        Err(unknown) => return first(Violation::UnknownVersions(unknown)),
    };
    let violation = |v| Observation::new(profile, Outcome::Violation(v), Vec::new(), Vec::new(), 0);
    if profile == Profile::First {
        let outside =
            construct_in_plan(plan).or_else(|| construct_in_values(invocation.args.values()));
        if let Some(construct) = outside {
            return violation(Violation::NotInProfile(construct));
        }
    }
    if profile == Profile::TypedAtoms && invocation.args.values().any(record_in_value) {
        return violation(Violation::NotInProfile(Construct::EffectOp));
    }
    if let Some(cap) = needed_capabilities(plan).difference(context.grant()).next() {
        return violation(Violation::CapabilityNotGranted(*cap));
    }
    if basis.id() != invocation.basis {
        return violation(Violation::BasisMismatch);
    }
    if let Err(v) = wellformed::check(plan) {
        return violation(v);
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
        if context.input_shapes().get(p).is_some_and(|s| !s.fits(v)) {
            return violation(Violation::InputOutsideShape(p.clone()));
        }
        env.insert(p.clone(), Binding::Bound(v.clone()));
    }
    let mut core = Core {
        profile,
        basis,
        intrinsics,
        tariff: context.tariff(),
        insts: Vec::new(),
        charge: 0,
        failures: Vec::new(),
        reads: Vec::new(),
        proposal: Vec::new(),
        violations: Vec::new(),
        overflowed: false,
    };
    let outcome = core.run(body, env, schedule, context.static_bound());
    match outcome {
        Ok(outcome) => Observation::new(profile, outcome, core.proposal, core.reads, core.charge),
        Err(v) => {
            // Only a broken bound is found on a complete run, so only its charge is the same under every
            // schedule. A violation that stops the run part-way reports no charge: what had been charged by
            // then depends on which steps the schedule fired first.
            let charge = match v {
                Violation::ChargeExceedsBound { charge, .. } => charge,
                _ => 0,
            };
            Observation::new(
                profile,
                Outcome::Violation(v),
                Vec::new(),
                Vec::new(),
                charge,
            )
        }
    }
}

struct Core<'p, 'a, B, I> {
    /// The pinned profile. The typed-atom profile's run-time rules apply only under it; under the first
    /// profile the core keeps its earlier results.
    profile: Profile,
    basis: &'a B,
    intrinsics: &'a I,
    tariff: &'a Tariff,
    insts: Vec<Inst<'p>>,
    charge: u64,
    failures: Vec<Occurrence>,
    reads: Vec<ReadDep>,
    proposal: Vec<Effect>,
    /// Root violations met so far, with the identity of the instance that could not fire.
    violations: Vec<(Identity, Violation)>,
    /// The charge passed the meter. Recorded, not raised, so that a root violation still takes precedence.
    overflowed: bool,
}

impl<'p, B: Basis, I: Intrinsics> Core<'p, '_, B, I> {
    fn run(
        &mut self,
        body: &'p Region,
        env: Env,
        schedule: &mut impl Schedule,
        bound: u64,
    ) -> Result<Outcome, Violation> {
        let result = self.instantiate(body, env, &[], &[], &[])?;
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
            let picked = ready.get(index).copied().unwrap_or(0);
            let before = self.insts.len();
            if let Err(v) = self.fire(picked) {
                // Ruling of 2026-12-05 (#474): a root violation does not stop the run. Its partial expansion
                // is discarded, its dependents become violated, and the least root is named at the end.
                self.insts.truncate(before);
                if let Some(x) = self.insts.get(picked) {
                    self.violations.push((x.id.clone(), v));
                }
                self.set(picked, State::Violated);
            }
            self.settle_handles();
            if fault::active(Fault::CancelSiblings) && !self.failures.is_empty() {
                self.insts
                    .iter_mut()
                    .filter(|i| i.state == State::Pending)
                    .for_each(|i| i.state = State::Blocked);
            }
        }
        if let Some((_, v)) = self.violations.iter().min_by(|a, b| a.0.cmp(&b.0)) {
            return Err(v.clone());
        }
        if self.overflowed {
            return Err(Violation::ChargeOverflow);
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

    /// Whether a binding depends on a violated instance (Section 4.3, first bullet of F*).
    fn violated(&self, b: &Binding) -> bool {
        match b {
            Binding::Bound(_) => false,
            Binding::Inst(i) => self
                .insts
                .get(*i)
                .is_some_and(|x| x.state == State::Violated),
            Binding::Gated(inner, guards) => {
                self.violated(inner) || guards.iter().any(|g| self.violated(&Binding::Inst(*g)))
            }
        }
    }

    /// Add a charge. An overflow saturates the meter and is recorded, not raised.
    pub(super) fn add_charge(&mut self, cost: Option<u64>) {
        if let Some(c) = cost.and_then(|c| self.charge.checked_add(c)) {
            self.charge = c;
        } else {
            self.overflowed = true;
            self.charge = u64::MAX;
        }
    }

    fn is_final(&self, b: &Binding) -> bool {
        match b {
            Binding::Bound(_) => true,
            Binding::Inst(i) => self
                .insts
                .get(*i)
                .is_some_and(|x| x.state != State::Pending),
            Binding::Gated(inner, guards) => {
                self.is_final(inner) && guards.iter().all(|g| self.is_final(&Binding::Inst(*g)))
            }
        }
    }

    fn value(&self, b: &Binding) -> Option<Value> {
        match b {
            Binding::Bound(v) => Some(v.clone()),
            Binding::Inst(i) => match self.insts.get(*i) {
                // A settled handle holds a flat binding to its round's result: the producing instance, or a
                // captured value (issue #489). Its own state holds no value.
                Some(x) if x.handle => match (&x.state, &x.join) {
                    (State::Done(_), Some(join)) => {
                        join.results.first().and_then(|b| self.value(b))
                    }
                    _ => None,
                },
                Some(x) => match &x.state {
                    State::Done(v) => Some(v.clone()),
                    _ => None,
                },
                None => None,
            },
            Binding::Gated(inner, guards) => guards
                .iter()
                .all(|g| self.value(&Binding::Inst(*g)).is_some())
                .then(|| self.value(inner))
                .flatten(),
        }
    }

    /// Settle every fold-round handle whose round result is final. Handles are pushed in round order and
    /// each refers only to earlier instances, so one pass in index order settles a chain completely.
    ///
    /// A settled handle keeps a flat binding to whatever produced the round's result: the producing
    /// instance, or the handle holding the fold's initial value, so a fold that returns its accumulator
    /// retains its initial value once, and resolving any handle takes at most two steps. A result that is a
    /// captured value is kept as that value, one copy per round (issue #489).
    fn settle_handles(&mut self) {
        for i in 0..self.insts.len() {
            let Some(x) = self.insts.get(i) else {
                continue;
            };
            if !x.handle || x.state != State::Pending {
                continue;
            }
            let Some(result) = x.join.as_ref().and_then(|j| j.results.first()) else {
                continue;
            };
            if !self.is_final(result) {
                continue;
            }
            let settled = self.available(result).then(|| self.flat(result));
            let Some(x) = self.insts.get_mut(i) else {
                continue;
            };
            if let Some(b) = settled {
                x.join = Some(Join {
                    results: vec![b],
                    collect: false,
                });
                x.state = State::Done(Value::Unit);
            } else {
                x.join = None;
                x.state = State::Blocked;
            }
        }
    }

    /// Whether a final binding has a value, without copying it: the same answer as `value(b).is_some()`.
    fn available(&self, b: &Binding) -> bool {
        match b {
            Binding::Bound(_) => true,
            Binding::Inst(i) => match self.insts.get(*i) {
                Some(x) if x.handle => match (&x.state, &x.join) {
                    (State::Done(_), Some(join)) => {
                        join.results.first().is_some_and(|r| self.available(r))
                    }
                    _ => false,
                },
                Some(x) => matches!(x.state, State::Done(_)),
                None => false,
            },
            Binding::Gated(inner, guards) => {
                guards.iter().all(|g| self.available(&Binding::Inst(*g))) && self.available(inner)
            }
        }
    }

    /// The binding a settled handle keeps for a result that has a value: its gates (which all passed) are
    /// dropped, and a settled handle is followed to its own target unless that target is a value.
    fn flat(&self, b: &Binding) -> Binding {
        match b {
            Binding::Gated(inner, _) => self.flat(inner),
            Binding::Inst(h) => match self.insts.get(*h) {
                Some(x) if x.handle => match x.join.as_ref().and_then(|j| j.results.first()) {
                    Some(Binding::Inst(target)) => Binding::Inst(*target),
                    _ => Binding::Inst(*h),
                },
                _ => Binding::Inst(*h),
            },
            Binding::Bound(v) => Binding::Bound(v.clone()),
        }
    }

    /// Ready instances, in canonical identity order. A fold-round handle is never offered to the schedule.
    fn ready(&self) -> Vec<InstId> {
        let mut out: Vec<InstId> = (0..self.insts.len())
            .filter(|i| {
                self.insts.get(*i).is_some_and(|x| {
                    let awaited = x.join.as_ref().map_or(&x.inputs, |j| &j.results);
                    x.state == State::Pending
                        && !x.handle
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
        let awaited = inst.join.as_ref().map_or(&inst.inputs, |j| &j.results);
        let tainted = awaited.iter().any(|b| self.violated(b))
            || inst
                .guards
                .iter()
                .any(|g| self.violated(&Binding::Inst(*g)));
        if tainted {
            self.set(i, State::Violated);
            return Ok(());
        }
        let Some(inst) = self.insts.get(i) else {
            return Ok(());
        };
        if let Some(join) = &inst.join {
            let values: Option<Vec<Value>> = join.results.iter().map(|b| self.value(b)).collect();
            // Rule P1's loop join (specification Section 1.5): neither `Bytes` nor a typed address may be
            // an element of a list.
            let new_kind = |v: &Value| matches!(v, Value::Bytes(_) | Value::Address(_));
            if self.profile == Profile::TypedAtoms
                && join.collect
                && values.as_ref().is_some_and(|v| v.iter().any(new_kind))
            {
                return Err(Violation::MalformedPlan(format!(
                    "loop at site {} would collect a Bytes value or a typed address",
                    inst.step.site.0
                )));
            }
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
        // A loop head charges nothing itself, so it needs no price: each round entry charges its own round
        // event, and a loop of zero rounds has none. A typed atom read is charged where it runs, because its
        // charge depends on what it delivers.
        let cost = if !inst.round && matches!(step.op, Op::Loop { .. } | Op::ReadAtom { .. }) {
            Some(0)
        } else if let Some(touched) = self.tariff.touched() {
            // `ambyte-tariff/3`: a round and a call touch no value, a branch selection touches its Bool
            // condition. Every other event depends on its result, so `execute` charges it.
            let bytes = match (&step.op, inst.round) {
                (_, true) | (Op::Call(..), false) => Some(0),
                (Op::If(..), false) => Some(1),
                _ => None,
            };
            match bytes {
                Some(t) => touched.price(t).ok(),
                None => Some(0),
            }
        } else {
            let kind = primitive(&step.op);
            Some(self.tariff.price(kind).ok_or(Violation::Unpriced(kind))?)
        };
        let round = inst.round;
        self.add_charge(cost);
        if round {
            self.set(i, State::Done(Value::Unit));
            return Ok(());
        }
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
            Op::Cmp(op, _, _)
                if matches!(self.profile, Profile::TypedAtoms | Profile::Effects)
                    && atoms::unsupported_comparison(*op, args) =>
            {
                Err(FailureCode::OperandType)
            }
            Op::Cmp(op, _, _) => self
                .first_profile_ordering(*op, step, args)?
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
                    Ok((vec![core.instantiate(arm, env, path, iters, &[])?], false))
                });
            }
            Op::Loop { .. } => return self.expand_loop(i, step, args),
            Op::Call(..) => return self.call(i, step, args),
            Op::Read(..) | Op::Has(_) | Op::Write { .. } => self.slot_op(i, step, args)?,
            Op::ReadAtom { .. } => self.atom_read(step, args)?,
            Op::RecordLit(fields) => Ok(Value::Record(
                fields
                    .iter()
                    .zip(args)
                    .map(|((name, _), v)| (name.clone(), v.clone()))
                    .collect(),
            )),
            Op::Project(_, field) => match arg(0)? {
                Value::Record(fields) => Ok(fields.get(field).cloned().ok_or_else(malformed)?),
                _ => return Err(malformed()),
            },
            Op::ListLen(_) => match arg(0)? {
                Value::List(items) => Ok(Value::U64(
                    u64::try_from(items.len()).map_err(|_| malformed())?,
                )),
                _ => return Err(malformed()),
            },
            // An index past the end is a failure of the step, as a missing slot is.
            Op::ListAt(..) => match (arg(0)?, arg(1)?) {
                (Value::List(items), Value::U64(i)) => usize::try_from(*i)
                    .ok()
                    .and_then(|i| items.get(i).cloned())
                    .ok_or(FailureCode::Missing),
                _ => return Err(malformed()),
            },
            Op::ScanEdges {
                max_items, item, ..
            } => match self.basis.scan_edges(arg(0)?) {
                None => Err(FailureCode::Missing),
                Some(items) => {
                    // Each item must fit its shape field by field, so a projection of it stays within
                    // the part the bound assumed.
                    let within = u64::try_from(items.len()).is_ok_and(|n| n <= *max_items)
                        && items.iter().all(|it| item.fits(it));
                    if within {
                        Ok(Value::List(items))
                    } else {
                        Err(FailureCode::TooLarge)
                    }
                }
            },
        };
        if let Some(touched) = self.tariff.touched() {
            if !matches!(step.op, Op::ReadAtom { .. }) {
                let t = touched_bytes(step, args, &result);
                self.add_charge(touched.price(t).ok());
            }
        }
        match result {
            Ok(v) => self.set(i, State::Done(v)),
            Err(code) => self.fail(i, code),
        }
        Ok(())
    }
}

/// The logical bytes a non-structured event touches under `ambyte-tariff/3` (Table 2 of
/// `docs/design/ambyte-tariff-3-decision.md`): value operands plus the value result. A slot key only locates
/// a slot, so a read touches what it delivers, and a read that fails touches nothing. A guard touches its
/// condition; a write the payload it stages.
fn touched_bytes(step: &Step, args: &[Value], result: &Result<Value, FailureCode>) -> u64 {
    use crate::tariff::logical_size;
    let size = |k: usize| args.get(k).map_or(0, logical_size);
    let delivered = || result.as_ref().map_or(0, logical_size);
    match &step.op {
        Op::Arith(..) | Op::Cmp(..) => size(0).saturating_add(size(1)).saturating_add(delivered()),
        Op::Require(_) => size(0),
        Op::Write { key, .. } => size(
            key.iter()
                .filter(|p| matches!(p, crate::ir::KeyPart::Ref(_)))
                .count(),
        ),
        Op::Project(..) => size(0).saturating_add(delivered()),
        Op::ListAt(..) => size(1).saturating_add(delivered()),
        Op::Const(_)
        | Op::Read(..)
        | Op::Has(_)
        | Op::RecordLit(_)
        | Op::ListLen(_)
        | Op::ScanEdges { .. } => delivered(),
        Op::Fail(_) | Op::If(..) | Op::Loop { .. } | Op::Call(..) | Op::ReadAtom { .. } => 0,
    }
}

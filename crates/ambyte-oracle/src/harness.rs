//! This module owns the host model: in-memory adapters, exact-basis ticks, conflict keys and settlement.
//!
//! A tick freezes its candidates and basis (D1) and considers intents in ingress order (D2). Each candidate is
//! first checked for exact-basis validity against the frozen parent S (N2, W1); a stale one is refused at once
//! (W2). A fresh one is selected if none of its keys overlaps a held key (D3). Every selected intent is
//! evaluated against S, then settled in ingress order (D4): a violation aborts the whole settlement, refusing
//! the violating intent terminally and leaving every other candidate pending (design decision O10); a failed outcome is terminal; a proposal that reads or writes a slot outside its keys is refused
//! terminally (2026-11-29 rulings); a proposal with two
//! effects on one target is refused (echo#1027's one-effect-per-slot rule, within one proposal); capacity is
//! allocated last. Every proposal that commits composes into one atomic successor S′ (N1). No intermediate
//! state is a parent or visible to evaluations, so accepting A never makes B stale within a tick. There is no
//! rebasing or retry: a host that wants to try again submits a new invocation (W3).
//!
//! The D1 freeze is enforced by `run_tick`'s signature: it borrows the candidates as `&[Intent]` for the whole
//! call and takes the store as `&mut MemoryStore`, so nothing can add a candidate or move the parent while
//! the tick evaluates.
//!
//! Under the typed-atom profile an operation's atom-read declarations cover its atom dependencies (rule P7):
//! they are checked at settlement only and reserve nothing, and the uncovered atom dependencies of every
//! complete observation are reported beside the decisions.

use std::collections::{BTreeMap, BTreeSet};

mod atoms;
mod settle;

use settle::{settle, uncovered_atoms};

use crate::atom::{NodeId, TypedAddress, WarpId};
use crate::context::{AdmittedContext, Invocation};
use crate::fault::{self, Fault};
use crate::ir::{ArithOp, CmpOp, IntTy, Program, Ty, Value};
use crate::observation::{Observation, Outcome, ReadDep};
use crate::ports::{AtomRead, Basis, BasisId, Intrinsic, IntrinsicFailure, Intrinsics, SlotRead};
use crate::profile::Profile;
use crate::schedule::Standard;

/// The host's mutable world: typed slots and the current commit parent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryStore {
    slots: BTreeMap<String, (Ty, Value)>,
    parent: BasisId,
}

impl MemoryStore {
    /// A store at parent 0 with these slots.
    #[must_use]
    pub fn new(slots: BTreeMap<String, (Ty, Value)>) -> Self {
        Self {
            slots,
            parent: BasisId(0),
        }
    }

    /// This store with another current parent, to test identity limits.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn with_parent(mut self, parent: BasisId) -> Self {
        self.parent = parent;
        self
    }

    /// The current commit parent.
    #[must_use]
    pub fn parent(&self) -> BasisId {
        self.parent
    }

    /// The current slots.
    #[must_use]
    pub fn slots(&self) -> &BTreeMap<String, (Ty, Value)> {
        &self.slots
    }

    /// A pinned snapshot of the current parent.
    #[must_use]
    pub fn basis(&self) -> MemoryBasis {
        MemoryBasis {
            id: self.parent,
            slots: self.slots.clone(),
            atoms: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }
}

/// An in-memory `Basis` adapter: one pinned snapshot.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryBasis {
    id: BasisId,
    slots: BTreeMap<String, (Ty, Value)>,
    atoms: atoms::Stored,
    edges: BTreeMap<Value, Vec<Value>>,
}

impl MemoryBasis {
    /// A snapshot with an identity and slots.
    #[must_use]
    pub fn new(id: BasisId, slots: BTreeMap<String, (Ty, Value)>) -> Self {
        Self {
            id,
            slots,
            atoms: BTreeMap::new(),
            edges: BTreeMap::new(),
        }
    }

    /// This snapshot with the outgoing edges of one source (effect profile).
    #[must_use]
    pub fn with_edges(mut self, source: Value, items: Vec<Value>) -> Self {
        self.edges.insert(source, items);
        self
    }
}

impl Basis for MemoryBasis {
    fn id(&self) -> BasisId {
        self.id
    }
    fn read_slot(&self, key: &str) -> SlotRead {
        self.slots
            .get(key)
            .map_or(SlotRead::Absent, |(t, v)| SlotRead::Present(*t, v.clone()))
    }
    fn read_atom(&self, address: &TypedAddress, max_bytes: u64) -> AtomRead {
        self.atom(address, max_bytes)
    }
    fn scan_edges(&self, source: &Value) -> Option<Vec<Value>> {
        self.edges.get(source).cloned()
    }
}

/// An in-memory `Intrinsics` adapter with checked arithmetic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryIntrinsics;

impl Intrinsics for MemoryIntrinsics {
    fn apply(&self, op: Intrinsic, a: &Value, b: &Value) -> Result<Value, IntrinsicFailure> {
        match (op, a, b) {
            (Intrinsic::Arith(o, IntTy::U64), Value::U64(lhs), Value::U64(rhs)) => checked(
                o,
                *lhs,
                *rhs,
                u64::checked_add,
                u64::checked_sub,
                u64::checked_mul,
            )
            .map(Value::U64),
            (Intrinsic::Arith(o, IntTy::I8), Value::I8(lhs), Value::I8(rhs)) => checked(
                o,
                *lhs,
                *rhs,
                i8::checked_add,
                i8::checked_sub,
                i8::checked_mul,
            )
            .map(Value::I8),
            (Intrinsic::Cmp(c), lhs, rhs) if lhs.ty().is_some() && lhs.ty() == rhs.ty() => {
                Ok(Value::Bool(match c {
                    CmpOp::Lt => lhs < rhs,
                    CmpOp::Le => lhs <= rhs,
                    CmpOp::Eq => lhs == rhs,
                    CmpOp::Ne => lhs != rhs,
                }))
            }
            _ => Err(IntrinsicFailure::OperandType),
        }
    }
}

/// Explicit checked arithmetic, independent of the build profile's overflow behaviour.
fn checked<T>(
    op: ArithOp,
    lhs: T,
    rhs: T,
    add: fn(T, T) -> Option<T>,
    sub: fn(T, T) -> Option<T>,
    mul: fn(T, T) -> Option<T>,
) -> Result<T, IntrinsicFailure> {
    let f = match op {
        ArithOp::Add => add,
        ArithOp::Sub => sub,
        ArithOp::Mul => mul,
    };
    f(lhs, rhs).ok_or(IntrinsicFailure::Overflow)
}

/// Conflict keys computed from an invocation's arguments: ownership domains.
///
/// Contract: deterministic and side-effect-free, a function of the arguments alone. The tick calls it only
/// for a fresh candidate (the stale check comes first, Table 8, D2) and may call it more than once; a key
/// function that is not pure can make results depend on those calls.
pub type KeyFn = fn(&BTreeMap<String, Value>) -> BTreeSet<String>;

/// Atom-read declarations computed from an invocation's arguments: the (warp, node) pairs its atom
/// dependencies may fall under (specification rule P7). They are checked by coverage only and reserve nothing.
///
/// Contract: as for [`KeyFn`], deterministic and side-effect-free.
pub type AtomReadsFn = fn(&BTreeMap<String, Value>) -> BTreeSet<(WarpId, NodeId)>;

/// The declaration function of an operation that declares no atom reads.
#[must_use]
pub fn no_atom_reads(_args: &BTreeMap<String, Value>) -> BTreeSet<(WarpId, NodeId)> {
    BTreeSet::new()
}

/// An admitted operation with its compiled key function and its atom-read declarations.
#[derive(Clone, Debug)]
pub struct Operation {
    /// The plan.
    pub plan: Program,
    /// The admission facts.
    pub context: AdmittedContext,
    /// The key function.
    pub keys: KeyFn,
    /// The atom-read declarations (typed-atom profile, rule P7); [`no_atom_reads`] for none.
    pub atom_reads: AtomReadsFn,
}

/// An invocation recorded at ingress.
#[derive(Clone, Debug)]
pub struct Intent<'o> {
    /// Ingress sequence number.
    pub seq: u64,
    /// The operation.
    pub op: &'o Operation,
    /// Arguments and named basis.
    pub invocation: Invocation,
}

/// What a tick decided for one intent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Settled in this tick's commit.
    Committed,
    /// The evaluation's own failure set (language layer; terminal).
    Failed,
    /// The named basis is not the current parent (host layer; terminal).
    RefusedStale,
    /// The proposal holds two effects on this target (host layer; terminal).
    RefusedDuplicateTarget(String),
    /// The proposal reads or writes this slot, which none of its keys covers (host layer; terminal).
    RefusedOutsideKeys(String),
    /// The evaluation reported a violation: something upstream is broken (host layer; terminal).
    RefusedViolation,
    /// A key was held by an earlier intent this tick; still pending.
    DeferredKeys,
    /// The tick's capacity was used up by earlier intents; still pending.
    DeferredCapacity,
    /// The evaluation attempt failed in infrastructure; void, still pending.
    Void,
    /// This tick's settlement was aborted, by another candidate's invariant violation (design decision O10)
    /// or because the parent identity is exhausted; nothing settled, the observation is kept, still pending.
    Aborted,
}

/// An intent's lifecycle: pending, or terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// Not yet terminal.
    Pending,
    /// Settled.
    Committed,
    /// Terminal language failure.
    Failed,
    /// Terminal stale-basis refusal.
    RefusedStale,
    /// Terminal duplicate-target refusal.
    RefusedDuplicateTarget,
    /// Terminal refusal of a proposal outside its keys.
    RefusedOutsideKeys,
    /// Terminal refusal of a violation.
    RefusedViolation,
}

/// The order selected evaluations finish in. It must never affect a decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletionOrder {
    /// In ingress order.
    Ingress,
    /// In reverse ingress order.
    Reversed,
}

/// A worker crash or host timeout during an evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InfrastructureFault;

/// One tick's decisions and the observations of the evaluations it performed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TickReport {
    /// Decisions by ingress sequence.
    pub decisions: BTreeMap<u64, Decision>,
    /// Observations by ingress sequence. An evaluation performed keeps its observation (W3).
    pub observations: BTreeMap<u64, Observation>,
    /// Coverage evidence by ingress sequence (typed-atom profile, rule P7): the atom dependencies of a
    /// complete observation that no atom-read declaration covers, in the observation's order. Host evidence
    /// beside the decision, outside the observation and its digest; a candidate with none has no entry.
    pub uncovered: BTreeMap<u64, Vec<ReadDep>>,
}

/// An evaluator the tick calls for each selected intent.
pub type EvaluateFn<'a> =
    dyn FnMut(&Intent<'_>, &MemoryBasis) -> Result<Observation, InfrastructureFault> + 'a;

/// The default evaluator: the core under the source schedule with the in-memory intrinsics.
///
/// # Errors
///
/// Never; the signature matches [`EvaluateFn`].
pub fn default_evaluate(
    intent: &Intent<'_>,
    basis: &MemoryBasis,
) -> Result<Observation, InfrastructureFault> {
    Ok(crate::evaluate(
        &intent.op.plan,
        &intent.invocation,
        &intent.op.context,
        basis,
        &MemoryIntrinsics,
        &mut Standard::Source,
    ))
}

/// A tick the reference harness refuses before evaluating anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickError {
    /// Two candidates share this ingress sequence number and at least one candidate of the tick is a
    /// typed-atom operation. The report is keyed by sequence number, and rule P7 binds a declaration to the
    /// candidate that produced the observation, so the harness requires distinct sequences for such a tick.
    /// A precondition of this harness, not a rule of the language.
    DuplicateSequence {
        /// The repeated sequence number.
        sequence: u64,
    },
}

/// Run one tick over the recorded ingress. `status` is updated in place.
///
/// # Errors
///
/// [`TickError::DuplicateSequence`] when two candidates share a sequence number and at least one candidate
/// is a typed-atom operation; nothing is evaluated and `status` is not changed. An all-first-profile tick
/// keeps the documented duplicate-sequence behaviour (specification Table 11).
pub fn run_tick(
    store: &mut MemoryStore,
    ingress: &[Intent<'_>],
    status: &mut BTreeMap<u64, Status>,
    capacity: u64,
    order: CompletionOrder,
    evaluator: &mut EvaluateFn<'_>,
) -> Result<TickReport, TickError> {
    if ingress.iter().any(|i| typed_atoms(i.op)) {
        let mut seen = BTreeSet::new();
        if let Some(dup) = ingress.iter().find(|i| !seen.insert(i.seq)) {
            return Err(TickError::DuplicateSequence { sequence: dup.seq });
        }
    }
    let basis = store.basis();
    let mut decisions = BTreeMap::new();
    let selected = select(store.parent, ingress, status, &mut decisions);
    let mut finishing = selected.clone();
    if order == CompletionOrder::Reversed {
        finishing.reverse();
    }
    let mut evaluated = Vec::new();
    for intent in &finishing {
        match evaluator(intent, &basis) {
            Ok(obs) => evaluated.push((*intent, obs)),
            Err(InfrastructureFault) => {
                decisions.insert(intent.seq, Decision::Void);
            }
        }
    }
    let report = Reported::of(evaluated);
    let settle_order = if fault::active(Fault::CapacityByCompletion) {
        &finishing
    } else {
        &selected
    };
    let candidates: Vec<Candidate<'_>> = settle_order
        .iter()
        .map(|i| Candidate::new(i, &report.observations))
        .collect();
    // O10: an invariant violation aborts the whole settlement. Each violating intent is refused terminally;
    // every other evaluated candidate settles nothing and stays pending, keeping its observation.
    let violates = |o: &Observation| matches!(o.outcome(), Outcome::Violation(_));
    if candidates
        .iter()
        .any(|c| c.observation.is_some_and(violates))
    {
        for c in &candidates {
            let Some(obs) = c.observation else { continue };
            if violates(obs) {
                status.insert(c.seq, Status::RefusedViolation);
                decisions.insert(c.seq, Decision::RefusedViolation);
            } else {
                decisions.insert(c.seq, Decision::Aborted);
            }
        }
        return Ok(report.with(decisions));
    }
    let mut remaining = capacity;
    let mut writes = Vec::new();
    let mut committed = Vec::new();
    for c in &candidates {
        let Some(obs) = c.observation else { continue };
        let (decision, terminal) = settle(obs, &c.keys, c.declared.as_ref(), &mut remaining);
        if decision == Decision::Committed {
            committed.push(c.seq);
            writes.extend(
                obs.proposal()
                    .iter()
                    .map(|e| (e.target.clone(), (e.ty, e.value.clone()))),
            );
        }
        if let Some(t) = terminal {
            status.insert(c.seq, t);
        }
        decisions.insert(c.seq, decision);
    }
    // O11: every commit is receipt-bearing and advances the parent, with or without effects. The parent
    // identity never wraps or saturates: at the last identity no commit is possible, so the settlement is
    // aborted and every candidate that would have committed stays pending.
    if !committed.is_empty() {
        if let Some(next) = store.parent.0.checked_add(1) {
            store.slots.extend(writes);
            store.parent = BasisId(next);
        } else {
            for seq in committed {
                status.insert(seq, Status::Pending);
                decisions.insert(seq, Decision::Aborted);
            }
        }
    }
    Ok(report.with(decisions))
}

/// The selection phase (D2, D3, D7): considers the pending intents in ingress order, refusing a stale one
/// before its keys are derived, deferring one whose keys overlap a held key, and selecting the rest.
fn select<'i, 'o>(
    parent: BasisId,
    ingress: &'i [Intent<'o>],
    status: &mut BTreeMap<u64, Status>,
    decisions: &mut BTreeMap<u64, Decision>,
) -> Vec<&'i Intent<'o>> {
    let mut held = BTreeSet::new();
    let mut selected = Vec::new();
    for intent in ingress {
        if *status.entry(intent.seq).or_insert(Status::Pending) != Status::Pending {
            continue;
        }
        // N2 (D2, D7): the basis is checked before keys are derived; nothing settles until the tick ends (N1).
        if intent.invocation.basis != parent {
            status.insert(intent.seq, Status::RefusedStale);
            decisions.insert(intent.seq, Decision::RefusedStale);
            continue;
        }
        let keys = (intent.op.keys)(&intent.invocation.args);
        if any_overlap(&held, &keys) {
            decisions.insert(intent.seq, Decision::DeferredKeys);
        } else {
            held.extend(keys);
            selected.push(intent);
        }
    }
    selected
}

/// What settlement uses about one candidate: its sequence number, slot keys, atom-read declarations (a
/// typed-atom candidate only) and the observation recorded under its sequence number. A tick with a
/// typed-atom candidate has distinct sequences (`TickError::DuplicateSequence`), so a typed-atom candidate's
/// observation is its own. For an all-first-profile tick that repeats a sequence number, a candidate is
/// settled against the surviving observation with its own keys (the documented gap, Table 11).
struct Candidate<'r> {
    seq: u64,
    keys: BTreeSet<String>,
    declared: Option<BTreeSet<(WarpId, NodeId)>>,
    observation: Option<&'r Observation>,
}

impl<'r> Candidate<'r> {
    fn new(intent: &Intent<'_>, observations: &'r BTreeMap<u64, Observation>) -> Self {
        Candidate {
            seq: intent.seq,
            keys: (intent.op.keys)(&intent.invocation.args),
            declared: typed_atoms(intent.op)
                .then(|| (intent.op.atom_reads)(&intent.invocation.args)),
            observation: observations.get(&intent.seq),
        }
    }
}

/// The report's observations and coverage evidence, by sequence number. In an all-first-profile tick a later
/// evaluation under a repeated sequence number replaces an earlier one (Table 11).
struct Reported {
    observations: BTreeMap<u64, Observation>,
    uncovered: BTreeMap<u64, Vec<ReadDep>>,
}

impl Reported {
    /// Record each evaluation in completion order. Coverage evidence (rule P7) is computed for each complete
    /// observation of a typed-atom candidate, against its declarations.
    fn of(evaluated: Vec<(&Intent<'_>, Observation)>) -> Self {
        let mut observations = BTreeMap::new();
        let mut uncovered = BTreeMap::new();
        for (intent, obs) in evaluated {
            if typed_atoms(intent.op) {
                let declared = (intent.op.atom_reads)(&intent.invocation.args);
                let missing = uncovered_atoms(&obs, Some(&declared));
                if !missing.is_empty() {
                    uncovered.insert(intent.seq, missing);
                }
            }
            observations.insert(intent.seq, obs);
        }
        Reported {
            observations,
            uncovered,
        }
    }

    fn with(self, decisions: BTreeMap<u64, Decision>) -> TickReport {
        TickReport {
            decisions,
            observations: self.observations,
            uncovered: self.uncovered,
        }
    }
}

/// Whether an operation's context pins the typed-atom profile or the effect profile, which extends it: the
/// host rules of both include rule P7 and the duplicate-sequence refusal.
fn typed_atoms(op: &Operation) -> bool {
    matches!(
        Profile::of(op.context.semantic_versions()),
        Ok(Profile::TypedAtoms | Profile::Effects)
    )
}

/// A defect in a pair of key functions (Listing 3, Table 11).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyDefect {
    /// Side `side` touched mutable slots outside its keys.
    OutsideKeys {
        /// `'A'` or `'B'`.
        side: char,
        /// The uncovered slots.
        slots: Vec<String>,
    },
    /// The keys are disjoint but `W_A ∩ (R_B ∪ W_B)` or `W_B ∩ R_A` is not empty.
    DisjointKeysInterfere,
}

/// The path components of a key or slot: `"buffer/1/head"` is `["buffer", "1", "head"]`.
fn components(path: &str) -> Vec<&str> {
    path.split('/').filter(|c| !c.is_empty()).collect()
}

/// Whether key `domain` covers `slot`: the slot's components start with all of the key's components.
/// So `buffer/1` covers `buffer/1/head` but not `buffer/10`. This is the oracle's declared resource model;
/// it does not establish that compiler keys cover real Echo reads, ranges, aliases or structural dependencies.
#[must_use]
pub fn covers(domain: &str, slot: &str) -> bool {
    components(slot).starts_with(&components(domain))
}

fn any_overlap(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    a.iter().any(|x| b.iter().any(|y| overlaps(x, y)))
}

/// Whether two keys overlap: either covers the other (ancestor and descendant conflict either way).
#[must_use]
pub fn overlaps(a: &str, b: &str) -> bool {
    covers(a, b) || covers(b, a)
}

/// A pair given to [`key_soundness`] holds an operation that is not of the first profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotFirstProfile {
    /// `'A'` or `'B'`: the first side whose context does not pin the first profile.
    pub side: char,
}

/// Check key soundness (L3) on one witness pair by evaluating both against one basis.
///
/// L3 is stated for the first profile only; the typed-atom profile claims no conflict-key property
/// (specification Table 1b, rule P7).
///
/// # Errors
///
/// [`NotFirstProfile`] when either side's context does not pin the first profile; nothing is evaluated.
pub fn key_soundness(
    a: &Intent<'_>,
    b: &Intent<'_>,
    basis: &MemoryBasis,
) -> Result<Vec<KeyDefect>, NotFirstProfile> {
    for (side, intent) in [('A', a), ('B', b)] {
        if Profile::of(intent.op.context.semantic_versions()) != Ok(Profile::First) {
            return Err(NotFirstProfile { side });
        }
    }
    let mut defects = Vec::new();
    let mut sides = Vec::new();
    for (side, intent) in [('A', a), ('B', b)] {
        let keys = (intent.op.keys)(&intent.invocation.args);
        let obs = default_evaluate(intent, basis).unwrap_or_else(|InfrastructureFault| {
            Observation::new(
                Profile::First,
                Outcome::Value(Value::Unit),
                Vec::new(),
                Vec::new(),
                0,
            )
        });
        // A first-profile observation has slot dependencies only.
        let reads: BTreeSet<String> = obs.reads().iter().map(atoms::key_text).collect();
        let writes: BTreeSet<String> = obs.proposal().iter().map(|e| e.target.clone()).collect();
        let outside: Vec<String> = reads
            .union(&writes)
            .filter(|s| !keys.iter().any(|k| covers(k, s)))
            .cloned()
            .collect();
        if !outside.is_empty() {
            defects.push(KeyDefect::OutsideKeys {
                side,
                slots: outside,
            });
        }
        sides.push((keys, reads, writes));
    }
    if let [(ka, ra, wa), (kb, rb, wb)] = sides.as_slice() {
        let interfere = !wa.is_disjoint(rb) || !wa.is_disjoint(wb) || !wb.is_disjoint(ra);
        if !any_overlap(ka, kb) && interfere {
            defects.push(KeyDefect::DisjointKeysInterfere);
        }
    }
    Ok(defects)
}

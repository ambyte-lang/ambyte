//! This module owns the compiler's semantic bound `U` for the v0 typed read.
//!
//! `U` is the specification's Section L2 bound in tariff units under
//! `ambyte-tariff/2`, computed over the compiler's own representation: one
//! Target IR intent and the Core type table that gives the read's maximum `M`.
//! Echo's ruling C008 fixes the domain (checks D1 to D7 below) and the
//! recurrence: for each read in order, the read's `5 + 1 × M`, then the
//! comparison's 2, then the guard's 1, each added in `executionOrder` with checked `u64` arithmetic.
//! Nothing here emits `U`; `emitted_bound` writes the result into the intent's
//! `semanticBound`, which this calculation never reads.
//!
//! # What this helper cannot see
//!
//! Domain check D8 (`graphReads`) and the lowering ceilings `maxReads` and
//! `maxReadBytes` are lowering configuration, outside the intent. This helper
//! neither observes nor enforces them. The compiler's application build
//! reads the presence of `graphReads` when it classifies the selected
//! configuration (Echo ruling C012; `emitted_bound`): a graph-read
//! configuration carries no bound, so this calculation is never run for it.
//! The configuration-aware lowerer and Echo's admission enforce the
//! ceilings. No operational ceiling ever
//! enters `U`: of C008's five ceilings, the three the intent carries
//! (`core_evaluation_budget`) are read by nothing here. The calculator accepts
//! any `M`, including values Echo's read decoder refuses (above 67,108,864),
//! because C008's overflow vectors are calculator-level.
//!
//! # Every field and variant the intent can carry
//!
//! PRICED names the tariff event; REFUSED names the domain rule (anything else
//! than the stated shape is refused, never priced as zero); IRRELEVANT says why
//! the item cannot carry or change a charged event.
//!
//! | Item | Treatment |
//! | --- | --- |
//! | `TargetIrIntent.operation_profile` | IRRELEVANT: a profile identifier, checked at admission; no execution |
//! | `TargetIrIntent.execution_order` | REFUSED (D6) unless `[read, requirement, read, requirement, ...]` of instruction ids, each pair resolved by id; fixes the event order |
//! | `TargetIrIntent.basis` | REFUSED (D7) unless a nonempty chain of input field projections, which price nothing |
//! | `TargetIrIntent.input_constraints` | REFUSED (D2) when nonempty |
//! | `TargetIrIntent.core_evaluation_budget` | IRRELEVANT: operational ceilings, never part of `U` |
//! | `TargetIrIntent.pure_bindings` | REFUSED (D1) when nonempty |
//! | `TargetIrIntent.requirements` | PRICED: exactly one per read; `Comparison` 2 then `Guard` 1 each (D4) |
//! | `TargetIrIntent.steps` | PRICED: one or more, of distinct input fields; each `TypedAtomRead` `5 + M` (D3) |
//! | `TargetIrIntent.external_action_requests` | REFUSED (D1) when nonempty |
//! | `TargetIrIntent.result` | REFUSED (D7) unless the read binding, an already priced value |
//! | `TargetIrIntent.semantic_bound` | IRRELEVANT: this calculation's own output, written after it runs; never an input |
//! | `TargetIrIntent.effect_bound`, `effect_keys` | IRRELEVANT: the `ambyte-tariff/3` effect profile, another calculation's output; never an input |
//! | `TargetIrStep.id` | REFUSED (D6) unless named by the order and distinct from the requirement's id |
//! | `TargetIrStep.binding` | its `id` names the read; its `ty` gives `M` (D3), resolved only by ruling V2 (below) |
//! | `TargetIrStep.effect` | IRRELEVANT: the semantic effect coordinate; Echo executes `target_intrinsic`, and lowering checks the pairing against the adapter's effect lowerings |
//! | `TargetIrStep.target_intrinsic` | REFUSED (D3) unless `echo.dpo@1.node-atom-read` |
//! | `TargetIrStep.input` | REFUSED (D5) unless one input field projection |
//! | `TargetIrStep.obstruction_failures` | IRRELEVANT: not read (ruling V1); a reordered, duplicated or unmatched list changes no charged event, and its structure is the decoders' to validate |
//! | `TargetIrStep.obstruction_arms` | REFUSED (`ReadObstructions`) unless each value is an argument-free, type-argument-free call |
//! | `CoreObstructionArm.binder` | IRRELEVANT: an annotation; the arm's call takes no argument, so the binder is never read |
//! | `CoreObstructionArm.value` | see `obstruction_arms`: the call names the obstruction coordinate the runtime reports; it is not evaluated, so it carries no event |
//! | `LocalRef.id` | identity: read binding (not `arg.0`) or the input root |
//! | `LocalRef.alpha_name` | IRRELEVANT: a display name |
//! | `LocalRef.ty` | read binding: gives `M`; elsewhere IRRELEVANT, an annotation checked by Core type integrity |
//! | `TargetIrRequirement.id` | REFUSED (D6) unless second in the order |
//! | `TargetIrRequirement.predicate` | REFUSED (D4) unless `Compare` with `Eq`; operands D5 |
//! | `TargetIrRequirement.on_failure` | REFUSED (D4) unless `Terminal` |
//! | `CoreObstructionReason.kind` | IRRELEVANT: an obstruction coordinate reported as data |
//! | `CoreObstructionReason.payload` | REFUSED (D4) when nonempty |
//! | `CoreBudget.{max_steps, max_allocated_bytes, max_output_bytes}` | IRRELEVANT: operational ceilings |
//! | `TargetIrOrderEntry::Instruction` | accepted as above; `For`, `Branch` REFUSED (D6) |
//! | `TargetIrRequireFailure::Terminal` | accepted; `ContinueObstructed` REFUSED (D4) |
//! | `CorePredicate::Compare` | PRICED as `Comparison`; `True`, `False`, `Not`, `All`, `Any` REFUSED (D4) |
//! | `CompareOp::Eq` | accepted; `Ne`, `Lt`, `Le`, `Gt`, `Ge` REFUSED (D4) |
//! | `CoreExpr::Local`, `CoreExpr::Field` | accepted only as the read binding or an input projection (D5, D7) |
//! | `CoreExpr::Call` | accepted only as an argument-free arm value (`ReadObstructions`); REFUSED elsewhere |
//! | `CoreExpr::{Const, Variant, Fold, Match, Record, OrderedRecord, List, If, Fail}` | REFUSED wherever they appear |
//! | `CoreType::Bytes` with `min` absent | gives `M`; an explicit `min` (even 0) and every other `CoreType` variant REFUSED (D3, ruling V2) |
//! | `TargetIrPureBinding`, `TargetIrExternalActionRequest`, `InputConstraint`, `TargetIrForEntry`, `TargetIrBranchEntry` and everything only they reach (`CoreMatchArm`, `CoreValue`, `CoreBound`, `CoreExternalActionBudget`, `ResourceRef`, `InputConstraintSource`) | REFUSED wholesale by their containing rule; nothing inside is read |
//!
//! Field names in projections price nothing (tariff decision, "Invocation
//! unpacking").
//!
//! # Exhaustiveness guarantee, stated exactly
//!
//! - Every ACCEPTED construct (each struct whose fields the calculation reads:
//!   `TargetIrIntent`, `CoreBudget`, `TargetIrStep`, `LocalRef`,
//!   `CoreObstructionArm`, `TargetIrRequirement`, `CoreObstructionReason`, and
//!   the accepted `CoreExpr::Local`, `CoreExpr::Field` and `CoreExpr::Call`
//!   variants) is destructured without a rest pattern, so a field added to any
//!   of them fails to compile here until it is classified.
//! - No enum match in this module has a wildcard or identifier catch-all arm;
//!   `clippy::wildcard_enum_match_arm` is denied, so a new variant fails
//!   `cargo clippy` here.
//! - REFUSED variants are matched with `{ .. }` or `(_)`: their fields need no
//!   classification, because the whole construct is refused whatever it holds.
//!   The same holds for the structs reachable only through refused
//!   constructs, listed in the table below.
//!
//! | Refused wholesale | Fields or variants covered | Refusing rule |
//! | --- | --- | --- |
//! | `TargetIrForEntry` | `id`, `binder`, `iterable`, `bound`, `body` | D6 (`Order`) |
//! | `TargetIrBranchEntry` | `id`, `predicate`, `then_entries`, `else_entries` | D6 (`Order`) |
//! | `TargetIrPureBinding` | `id`, `binding`, `value`, `failure_arms` | D1 (`IntentFields`) |
//! | `TargetIrExternalActionRequest` | `id`, `binding`, `operation`, `input_type`, `settlement_type`, `input_schema`, `settlement_schema`, `input`, `authority_scope`, `basis`, `budget`, `reconciliation_law` | D1 (`IntentFields`) |
//! | `CoreExternalActionBudget` (inside an external action) | `max_settlement_bytes`, `max_attempts` | D1 (`IntentFields`) |
//! | `ResourceRef` (inside an external action) | `coordinate`, `digest` | D1 (`IntentFields`) |
//! | `InputConstraint` | `coordinate`, `source`, `predicate` | D2 (`NoInputConstraints`) |
//! | `InputConstraintSource` | `Where`, `Compiler` | D2 (`NoInputConstraints`) |
//! | `CoreMatchArm` (inside `CoreExpr::Match`) | `case`, `binder`, `body` | refused with `Match` wherever it appears |
//! | `CoreValue` (inside `CoreExpr::Const`) | `Null`, `Bool`, `Int`, `String`, `Bytes` | refused with `Const` wherever it appears |
//! | `CoreBound` (inside `TargetIrForEntry`) | `Literal`, `Coordinate` | D6 (`Order`) |
//!
//! That is 35 further fields and 9 further variants, none read.
//!
//! # Which read types are priced (ruling V2)
//!
//! A bound is carried for a read only when every party resolves its type text
//! to the same `Bytes` definition (ambyte-lang/ambyte#394). With `C` the
//! consuming Core's coordinate and `X` the read binding's type text, exactly
//! two cases are priced: (1) `X` is an unqualified name `T`, the table defines
//! `T` and not `C.T`; (2) `X` is an exact table key qualified by a coordinate
//! other than `C`. In both, the definition is `Bytes` with `max` and no `min`.
//! "Qualified by a coordinate" is decided from the Core's imports, exactly as
//! the compiler qualifies imported and local types (`bound_read_definition`),
//! the same procedure as Echo's calculation. Everything else is
//! `UnsupportedConstruct` (`OneRead`): `X` qualified by `C`, an unqualified `X`
//! with `C.X` also defined, a dotted `X` no import (or more than one) qualifies, an inline structural spelling such as
//! `Bytes<max=7>`, an explicit `min`, another definition, a reserved name.
//! This resolver is the bound's own; the compiler's general type lookup is
//! unchanged. The emission that calls this calculation also requires D3's
//! range `1 <= M <= 67,108,864`.
//!
//! # What agreement with another calculation means (ruling V3)
//!
//! This calculation and Echo's agree when they return the same complete
//! tagged success `(tariff, units)`, or both `UnsupportedTariff`, or both
//! `InvalidBound` with the same subreason (`Overflow`, `MissingPrice`,
//! `UnsupportedConstruct`). The named domain rule, the event locator and any
//! diagnostic text are not part of that comparison. C008 fixes tariff
//! rejection before the domain, the whole domain before arithmetic, and the
//! read, comparison, guard order of summation; it fixes no order among the
//! domain conditions D1 to D8, so two implementations may name different
//! rules for one intent.
//!
//! # Failure keys: an admission difference
//!
//! The calculator does not read the failure list (ruling V1), nor require
//! that the keys are the four Echo read failures. Echo's decoder and the oracle's
//! translator require exactly those four. Ruling C008's domain (D1 to D8) does
//! not name the failure keys, and a mapping only names the coordinate a failed
//! read reports, so a missing or different key changes no charged event: every
//! read outcome is charged within `5 + M`. Requiring the four keys is left to
//! admission.

// Exhaustiveness guard: an enum match in this module may not use a wildcard
// arm, so a new Target IR or Core variant fails to compile here.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::compiler::{CompilerError, CompilerErrorKind, CompilerStage};
use std::collections::BTreeMap;

use crate::canonical::{digest_value, CanonicalValue};

use crate::core_ir::{
    classify_core_type_reference, CompareOp, CoreBudget, CoreExpr, CoreModule, CoreObstructionArm,
    CoreObstructionReason, CorePredicate, CoreType, CoreTypeReference, LocalRef,
    CORE_APPLICATION_INPUT_LOCAL_ID,
};
use crate::token::Span;

use super::{
    TargetIrIntent, TargetIrOrderEntry, TargetIrRequireFailure, TargetIrRequirement, TargetIrStep,
};

/// The reserved bare constructor names, which a `named-ref` excludes (the
/// language specification, "Core Type Reference Identity": the bare
/// constructors of `structural-ref`, among them the wire spelling
/// `edict.external-action.request/v1`, and those the Core classifier
/// reserves). Never a read type, even with a table entry under the name; the
/// intrinsic scalar names are refused by `classify_core_type_reference`.
const RESERVED_BARE_NAMES: [&str; 12] = [
    "String",
    "Bytes",
    "Record",
    "Option",
    "List",
    "Map",
    "CapabilityRef",
    "edict.external-action.request/v1",
    "ExternalActionRequest",
    "Nominal",
    "Variant",
    "anonymous.record",
];

/// The one read intrinsic of the domain (ruling C008, D3).
const NODE_ATOM_READ: &str = "echo.dpo@1.node-atom-read";

/// A charged event of the domain, in `executionOrder` (ruling C008, Table 52).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChargedEvent {
    /// The typed atom read, bounded by `a + b × M`.
    TypedAtomRead,
    /// The requirement's equality comparison.
    Comparison,
    /// The requirement's guard.
    Guard,
}

/// The domain check of ruling C008 that a program failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundDomainRule {
    /// D1: no pure bindings and no external action requests.
    IntentFields,
    /// D2: `inputConstraints` is empty.
    NoInputConstraints,
    /// D3: one or more `echo.dpo@1.node-atom-read` steps of distinct input
    /// fields, each bound to a `Bytes` type (the name is the single-read
    /// domain's, kept so refusals stay stable).
    OneRead,
    /// D3: every obstruction arm is an argument-free call naming an
    /// obstruction coordinate (the failure list is not validated, ruling V1).
    ReadObstructions,
    /// D4: exactly one `==` requirement per read, terminal with an empty payload.
    OneEqualityRequirement,
    /// D5: operands and the read's input are the read binding or one input field.
    Operands,
    /// D6: `executionOrder` is exactly read 1, requirement 1, read 2, requirement 2, and so on.
    Order,
    /// D7: the result is the read binding and the basis a chain of input fields.
    ResultAndBasis,
}

/// Why the compiler could not compute `U`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SemanticBoundError {
    /// An addition or multiplication left `u64` at this event.
    Overflow {
        /// The event whose contribution or addition overflowed.
        event: ChargedEvent,
    },
    /// The tariff has no price for this charged event.
    MissingPrice {
        /// The unpriced event.
        event: ChargedEvent,
    },
    /// The program is outside the bound domain; it is never priced as zero.
    UnsupportedConstruct {
        /// The first domain check that failed.
        rule: BoundDomainRule,
    },
}

impl SemanticBoundError {
    /// The compile-time refusal for this failure: `InvalidBound`, whose message
    /// names the subreason `Overflow`, `MissingPrice` or `UnsupportedConstruct`.
    #[must_use]
    pub fn to_compiler_error(&self, span: Span) -> CompilerError {
        let message = match self {
            Self::Overflow { event } => format!("typed read bound U: Overflow at {event:?}"),
            Self::MissingPrice { event } => {
                format!("typed read bound U: MissingPrice for {event:?}")
            }
            Self::UnsupportedConstruct { rule } => {
                format!("typed read bound U: UnsupportedConstruct ({rule:?})")
            }
        };
        CompilerError {
            stage: CompilerStage::LowerCore,
            kind: CompilerErrorKind::InvalidBound,
            message,
            span,
            signature_mismatch: None,
            budget_excess: None,
        }
    }
}

/// A price under `ambyte-tariff/2`.
#[derive(Clone, Copy)]
enum Price {
    /// A fixed price per event.
    Fixed(u64),
    /// The typed atom read's static bound `lookup + per_byte × M`.
    Read { lookup: u64, per_byte: u64 },
}

/// `ambyte-tariff/2` (`docs/design/ambyte-tariff-2-decision.md`, Table 2) for
/// the events of the domain.
const AMBYTE_TARIFF_2: [(ChargedEvent, Price); 3] = [
    (
        ChargedEvent::TypedAtomRead,
        Price::Read {
            lookup: 5,
            per_byte: 1,
        },
    ),
    (ChargedEvent::Comparison, Price::Fixed(2)),
    (ChargedEvent::Guard, Price::Fixed(1)),
];

/// Compute `U` for a bounded typed-read intent under `ambyte-tariff/2`.
///
/// `core` supplies the type table that gives the read binding's `Bytes` maximum
/// `M`. The whole intent is checked against ruling C008's domain before
/// anything is added. The function is pure and does not allocate in
/// proportion to its input.
///
/// # Errors
/// [`SemanticBoundError::UnsupportedConstruct`] when the intent is outside the
/// domain, [`SemanticBoundError::MissingPrice`] when an event has no price, and
/// [`SemanticBoundError::Overflow`] when the checked sum leaves `u64`.
pub fn typed_read_semantic_bound(
    core: &CoreModule,
    intent: &TargetIrIntent,
) -> Result<u64, SemanticBoundError> {
    let maxima = typed_read_domain(core, intent)?;
    price_typed_reads(&maxima)
}

/// Sum the domain's charged events for the reads of maxima `maxima`, in
/// `executionOrder` (each read, then its comparison, then its guard), with
/// checked `u64` arithmetic. Called only after the whole domain has been
/// checked (C008: the domain before arithmetic).
///
/// For `N` reads of maxima `M_1 .. M_N` this is
/// `U = sum_i (a + b * M_i) + N * (cmp + guard)` with `a = 5`, `b = 1`,
/// `cmp = 2` and `guard = 1`, that is `sum_i (5 + M_i) + 3 * N`: the exact
/// static recurrence, unscaled. It is attained when every read holds its
/// maximum and every guard passes, as in the retained two-read fixture;
/// other programs of the domain may be unable to attain it (a narrower
/// expected field can stop the first guard from passing). For `N = 1` it is C008's `(5 + M) + 2 + 1`.
pub(super) fn price_typed_reads(maxima: &[u64]) -> Result<u64, SemanticBoundError> {
    maxima.iter().try_fold(0u64, |sum, max| {
        [
            ChargedEvent::TypedAtomRead,
            ChargedEvent::Comparison,
            ChargedEvent::Guard,
        ]
        .into_iter()
        .try_fold(sum, |sum, event| {
            let overflow = SemanticBoundError::Overflow { event };
            let contribution = match price(event)? {
                Price::Fixed(price) => price,
                Price::Read { lookup, per_byte } => per_byte
                    .checked_mul(*max)
                    .and_then(|bytes| lookup.checked_add(bytes))
                    .ok_or(overflow)?,
            };
            sum.checked_add(contribution).ok_or(overflow)
        })
    })
}

fn price(event: ChargedEvent) -> Result<Price, SemanticBoundError> {
    AMBYTE_TARIFF_2
        .iter()
        .find(|(priced, _)| *priced == event)
        .map(|(_, price)| *price)
        .ok_or(SemanticBoundError::MissingPrice { event })
}

/// Check D1 to D7 over every field of the intent and return each read's `M`,
/// in `executionOrder`.
///
/// The domain is a straight-line sequence of `N >= 1` typed reads of distinct
/// declared atoms (distinct input fields), each read followed by its own
/// `==` requirement against one input field, in the order read 1,
/// requirement 1, read 2, requirement 2, and so on; no read lies inside a
/// branch, loop or call. The result is one of the read bindings. With `N = 1`
/// this is exactly C008's domain.
///
/// The exhaustiveness guarantee is the one stated in the module documentation
/// and no stronger: every accepted construct is destructured without a rest
/// pattern and no enum match has a wildcard arm, so a field or variant added
/// to an accepted construct stops this module from compiling until it is
/// classified. A field added inside a construct that is refused wholesale
/// does not, and need not: its containing construct stays refused.
pub(super) fn typed_read_domain(
    core: &CoreModule,
    intent: &TargetIrIntent,
) -> Result<Vec<u64>, SemanticBoundError> {
    let TargetIrIntent {
        operation_profile: _,
        execution_order,
        basis,
        input_constraints,
        core_evaluation_budget,
        pure_bindings,
        requirements,
        steps,
        external_action_requests,
        result,
        // The emitted bound: this calculation's output, never its input.
        semantic_bound: _,
        // An effect intent's tariff/3 profile: another calculation's output, never this one's input.
        effect_bound: _,
        effect_keys: _,
    } = intent;
    // Operational ceilings: never part of `U` (named so a new field must be
    // classified here).
    let CoreBudget {
        max_steps: _,
        max_allocated_bytes: _,
        max_output_bytes: _,
    } = core_evaluation_budget;
    if !pure_bindings.is_empty() || !external_action_requests.is_empty() {
        return refuse(BoundDomainRule::IntentFields);
    }
    if !input_constraints.is_empty() {
        return refuse(BoundDomainRule::NoInputConstraints);
    }
    if steps.is_empty() {
        return refuse(BoundDomainRule::OneRead);
    }
    // Each read is compared exactly once: one requirement per read.
    if requirements.len() != steps.len() {
        return refuse(BoundDomainRule::OneEqualityRequirement);
    }
    // Pairs are resolved by id along `executionOrder`, as the Target IR order
    // validator does, so table storage order is not part of membership.
    let Some(order) = execution_order.as_deref() else {
        return refuse(BoundDomainRule::Order);
    };
    if order.len() != steps.len().saturating_mul(2) {
        return refuse(BoundDomainRule::Order);
    }
    let mut maxima = Vec::with_capacity(steps.len());
    let mut bindings: Vec<&str> = Vec::with_capacity(steps.len());
    let mut atoms: Vec<&str> = Vec::with_capacity(steps.len());
    let mut seen: Vec<&str> = Vec::with_capacity(order.len());
    for pair in order.chunks(2) {
        let [read_entry, requirement_entry] = pair else {
            return refuse(BoundDomainRule::Order);
        };
        let (Some(read_id), Some(requirement_id)) = (
            instruction_id(read_entry),
            instruction_id(requirement_entry),
        ) else {
            return refuse(BoundDomainRule::Order);
        };
        if seen.contains(&read_id) || seen.contains(&requirement_id) || read_id == requirement_id {
            return refuse(BoundDomainRule::Order);
        }
        seen.push(read_id);
        seen.push(requirement_id);
        let unique = |count: usize| count == 1;
        if !unique(steps.iter().filter(|step| step.id == read_id).count())
            || !unique(
                requirements
                    .iter()
                    .filter(|r| r.id == requirement_id)
                    .count(),
            )
        {
            return refuse(BoundDomainRule::Order);
        }
        let (Some(read), Some(requirement)) = (
            steps.iter().find(|step| step.id == read_id),
            requirements.iter().find(|r| r.id == requirement_id),
        ) else {
            return refuse(BoundDomainRule::Order);
        };
        let (max, read_binding, atom) = typed_read_pair(core, read, requirement)?;
        // Distinct declared atoms, distinct bindings: a repeated one is
        // outside the domain.
        if atoms.contains(&atom) || bindings.contains(&read_binding) {
            return refuse(BoundDomainRule::OneRead);
        }
        atoms.push(atom);
        bindings.push(read_binding);
        maxima.push(max);
    }
    let basis_is_input_fields = basis
        .as_ref()
        .and_then(input_field_depth)
        .is_some_and(|depth| depth >= 1);
    if !local_id(result).is_some_and(|id| bindings.contains(&id)) || !basis_is_input_fields {
        return refuse(BoundDomainRule::ResultAndBasis);
    }
    Ok(maxima)
}

/// The read maximum of every `echo.dpo@1.node-atom-read` step of `intent`
/// typed through one of C013 V2's two named-type cases (an unqualified name
/// the table defines and the consuming Core does not, or a table key
/// qualified by another coordinate) whose definition is `Bytes` with `max`
/// and no `min`, in step order. Only these reads are range-checked. Any other
/// read (an inline structural spelling, an explicit `min`, a type qualified by
/// the consuming Core, another definition) has no maximum here and is not
/// listed.
/// Reads are steps: a read never occurs elsewhere in an intent.
pub(super) fn node_atom_read_maxima(core: &CoreModule, intent: &TargetIrIntent) -> Vec<u64> {
    intent
        .steps
        .iter()
        .filter_map(|step| read_maximum(core, &step.target_intrinsic, &step.binding.ty))
        .collect()
}

/// Check one read and its own requirement against D3 to D5; return the read's
/// `M`, its binding id and its declared atom.
fn typed_read_pair<'a>(
    core: &CoreModule,
    read: &'a TargetIrStep,
    requirement: &'a TargetIrRequirement,
) -> Result<(u64, &'a str, &'a str), SemanticBoundError> {
    let TargetIrStep {
        id: _,
        binding:
            LocalRef {
                id: read_binding,
                alpha_name: _,
                ty: read_type,
            },
        effect: _,
        target_intrinsic,
        input: _,
        // Ruling V1: the failure list changes no charged event and is not
        // validated here; only the arms' shape is.
        obstruction_failures: _,
        obstruction_arms,
    } = read;
    let Some(max) = read_maximum(core, target_intrinsic, read_type) else {
        return refuse(BoundDomainRule::OneRead);
    };
    if !obstruction_arms_are_coordinates(obstruction_arms) {
        return refuse(BoundDomainRule::ReadObstructions);
    }
    let TargetIrRequirement {
        id: _,
        predicate,
        on_failure,
    } = requirement;
    let Some((left, right)) = equality_operands(predicate, on_failure) else {
        return refuse(BoundDomainRule::OneEqualityRequirement);
    };
    let read_binding = read_binding.as_str();
    if read_binding == CORE_APPLICATION_INPUT_LOCAL_ID {
        return refuse(BoundDomainRule::Operands);
    }
    // The read binding on exactly one side, a direct input field on the
    // other.
    let is_read = |expr: &CoreExpr| local_id(expr) == Some(read_binding);
    let is_field = |expr: &CoreExpr| input_field_depth(expr) == Some(1);
    let operands_ok = (is_read(left) && is_field(right)) || (is_field(left) && is_read(right));
    if !operands_ok {
        return refuse(BoundDomainRule::Operands);
    }
    let Some(atom) = input_field_name(&read.input) else {
        return refuse(BoundDomainRule::Operands);
    };
    Ok((max, read_binding, atom))
}

fn refuse<T>(rule: BoundDomainRule) -> Result<T, SemanticBoundError> {
    Err(SemanticBoundError::UnsupportedConstruct { rule })
}

fn read_maximum(core: &CoreModule, intrinsic: &str, read_type: &str) -> Option<u64> {
    if intrinsic != NODE_ATOM_READ {
        return None;
    }
    match bound_read_definition(core, read_type)? {
        CoreType::Bytes { min: None, max } => Some(*max),
        CoreType::Bytes { .. }
        | CoreType::Bool
        | CoreType::Unit
        | CoreType::Int { .. }
        | CoreType::String { .. }
        | CoreType::Nominal { .. }
        | CoreType::Record { .. }
        | CoreType::Variant { .. }
        | CoreType::Option { .. }
        | CoreType::List { .. }
        | CoreType::Map { .. }
        | CoreType::CapabilityRef { .. }
        | CoreType::ExternalActionRequest { .. } => None,
    }
}

/// A read's failure mappings carry no charged event when every arm value is
/// an argument-free, type-argument-free call: the obstruction coordinate the
/// runtime reports, never evaluated as a call. The arm binder is an unused
/// annotation, since the call takes no argument. An arm that builds a
/// payload (ambyte-lang/ambyte#448) is outside the domain. The `obstructionFailures`
/// list is not read (ruling V1): structural validation of the list belongs
/// to the validators that decode the intent.
fn obstruction_arms_are_coordinates(arms: &BTreeMap<String, CoreObstructionArm>) -> bool {
    arms.values().all(|arm| {
        let CoreObstructionArm {
            binder: _,
            value,
            payload,
        } = arm;
        payload.is_empty() && is_coordinate_call(value)
    })
}

/// The `Bytes` definition a read's type text `X` designates for the bound, by
/// ruling V2 (ambyte-lang/ambyte#394), or `None` when the bound domain
/// refuses it. With `C` the consuming Core's coordinate, exactly two cases
/// are resolved:
///
/// 1. `X` contains no `.`; the table defines `X` and not `C.X`.
/// 2. `X` is `D.N`, with `N` nonempty, for exactly one distinct imported
///    coordinate `D` other than `C`, and `X` is a table key (other keys,
///    `C.X` included, do not matter). Several imports of `D` (aliases of one
///    lawpack) count once when they share one digest; two digests refuse.
///
/// The type-reference grammar gives no rule for splitting a dotted name into
/// coordinate and name, so "qualified by `D`" is decided from the Core alone:
/// `X` begins with `D.` for a `D` among the Core's imports. That is exactly how
/// the compiler qualifies an imported type (`<import coordinate>.<suffix>`) and
/// a local one (`C.<name>`). `X` beginning with `C.` is refused first, even with an empty suffix
/// (Echo's decoders strip `C.` before any lookup); imports are considered only
/// after that, each requiring a nonempty name. Also refused are the
/// undecidable cases, a dotted `X` with no imported qualifier and an `X` that
/// more than one import could qualify. Echo's calculation applies the same
/// procedure. Inline structural spellings, intrinsic and reserved bare
/// constructor names (refused before any table lookup, even when the table
/// has an entry under that name) and anything else are refused. This is the bound's own resolver: the compiler's general type
/// lookup (`resolved_core_type`) is unchanged.
fn bound_read_definition<'a>(core: &'a CoreModule, read_type: &str) -> Option<&'a CoreType> {
    if RESERVED_BARE_NAMES.contains(&read_type) {
        return None;
    }
    let CoreTypeReference::Named = classify_core_type_reference(read_type)? else {
        return None;
    };
    let qualified_by = |coordinate: &str| {
        read_type
            .strip_prefix(coordinate)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|name| !name.is_empty())
    };
    // The consuming prefix first, empty suffix included: Echo's decoders strip
    // `C.` before any lookup, so no text under `C.` may reach an import.
    if read_type.starts_with(&format!("{}.", core.coordinate)) {
        return None;
    }
    // Distinct qualifying coordinates. Imports with one coordinate are one
    // qualifier (aliases of one lawpack) only when they carry one digest;
    // otherwise which definition the text names is undecided.
    // Digests are compared as canonical identities (`digest_value`): a
    // review string's hexadecimal case does not change the digest. An
    // undecodable digest fails closed.
    let mut qualifiers: BTreeMap<&str, Vec<Option<CanonicalValue>>> = BTreeMap::new();
    for import in &core.imports {
        let coordinate = import.resource.coordinate.as_str();
        if coordinate != core.coordinate && qualified_by(coordinate) {
            let digest = match import.resource.digest.as_deref() {
                Some(digest) => Some(digest_value(digest).ok()?),
                None => None,
            };
            let digests = qualifiers.entry(coordinate).or_default();
            if !digests.contains(&digest) {
                digests.push(digest);
            }
        }
    }
    if qualifiers.len() > 1
        || qualifiers.values().any(|digests| digests.len() > 1)
        || (qualifiers.is_empty() && read_type.contains('.'))
    {
        return None;
    }
    let qualifiers = qualifiers.len();
    // The both-key restriction is the local pair `X` and `C.X` (case 1); an
    // external qualified key is selected whatever else the table holds.
    if qualifiers == 0
        && core
            .types
            .contains_key(&format!("{}.{read_type}", core.coordinate))
    {
        return None;
    }
    core.types.get(read_type)
}

fn is_coordinate_call(value: &CoreExpr) -> bool {
    match value {
        CoreExpr::Call {
            callee: _,
            type_args,
            args,
        } => type_args.is_empty() && args.is_empty(),
        CoreExpr::Local { .. }
        | CoreExpr::Const(_)
        | CoreExpr::Variant { .. }
        | CoreExpr::Fold { .. }
        | CoreExpr::Match { .. }
        | CoreExpr::Record { .. }
        | CoreExpr::OrderedRecord { .. }
        | CoreExpr::List { .. }
        | CoreExpr::Field { .. }
        | CoreExpr::If { .. }
        | CoreExpr::Fail { .. } => false,
    }
}

fn equality_operands<'a>(
    predicate: &'a CorePredicate,
    on_failure: &TargetIrRequireFailure,
) -> Option<(&'a CoreExpr, &'a CoreExpr)> {
    let reason = match on_failure {
        TargetIrRequireFailure::Terminal { reason } => reason,
        TargetIrRequireFailure::ContinueObstructed { .. } => return None,
    };
    // The reason's kind is an obstruction coordinate reported as data.
    let CoreObstructionReason { kind: _, payload } = reason;
    if !payload.is_empty() {
        return None;
    }
    match predicate {
        CorePredicate::Compare { op, left, right } => match op {
            CompareOp::Eq => Some((left, right)),
            CompareOp::Ne | CompareOp::Lt | CompareOp::Le | CompareOp::Gt | CompareOp::Ge => None,
        },
        CorePredicate::True
        | CorePredicate::False
        | CorePredicate::Not(_)
        | CorePredicate::All(_)
        | CorePredicate::Any(_) => None,
    }
}

fn instruction_id(entry: &TargetIrOrderEntry) -> Option<&str> {
    match entry {
        TargetIrOrderEntry::Instruction(id) => Some(id),
        TargetIrOrderEntry::For(_) | TargetIrOrderEntry::Branch(_) => None,
    }
}

/// The id of a local reference; its alpha name and type annotation are
/// validated by Core type integrity, not here, and price nothing.
fn local_id(expr: &CoreExpr) -> Option<&str> {
    match expr {
        CoreExpr::Local {
            reference:
                LocalRef {
                    id,
                    alpha_name: _,
                    ty: _,
                },
        } => Some(id),
        CoreExpr::Const(_)
        | CoreExpr::Variant { .. }
        | CoreExpr::Fold { .. }
        | CoreExpr::Match { .. }
        | CoreExpr::Record { .. }
        | CoreExpr::OrderedRecord { .. }
        | CoreExpr::List { .. }
        | CoreExpr::Field { .. }
        | CoreExpr::Call { .. }
        | CoreExpr::If { .. }
        | CoreExpr::Fail { .. } => None,
    }
}

/// The number of field projections over the intent input, or `None` when the
/// expression is not such a chain. The bare input has depth 0. A field name
/// selects data and prices nothing ("Invocation unpacking").
fn input_field_depth(expr: &CoreExpr) -> Option<usize> {
    let mut depth = 0usize;
    let mut current = expr;
    loop {
        match current {
            CoreExpr::Field { base, field: _ } => {
                depth = depth.checked_add(1)?;
                current = base;
            }
            CoreExpr::Local {
                reference:
                    LocalRef {
                        id,
                        alpha_name: _,
                        ty: _,
                    },
            } => return (id == CORE_APPLICATION_INPUT_LOCAL_ID).then_some(depth),
            CoreExpr::Const(_)
            | CoreExpr::Variant { .. }
            | CoreExpr::Fold { .. }
            | CoreExpr::Match { .. }
            | CoreExpr::Record { .. }
            | CoreExpr::OrderedRecord { .. }
            | CoreExpr::List { .. }
            | CoreExpr::Call { .. }
            | CoreExpr::If { .. }
            | CoreExpr::Fail { .. } => return None,
        }
    }
}

/// The name of the one input field `expr` projects (`input.name`), or `None`
/// for any other expression. Names the declared atom a read addresses.
fn input_field_name(expr: &CoreExpr) -> Option<&str> {
    match expr {
        CoreExpr::Field { base, field } if input_field_depth(base) == Some(0) => {
            Some(field.as_str())
        }
        CoreExpr::Field { .. }
        | CoreExpr::Local { .. }
        | CoreExpr::Const(_)
        | CoreExpr::Variant { .. }
        | CoreExpr::Fold { .. }
        | CoreExpr::Match { .. }
        | CoreExpr::Record { .. }
        | CoreExpr::OrderedRecord { .. }
        | CoreExpr::List { .. }
        | CoreExpr::Call { .. }
        | CoreExpr::If { .. }
        | CoreExpr::Fail { .. } => None,
    }
}

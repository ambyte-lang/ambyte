//! This module owns the compiler's semantic bound `U` for the v0 typed read.
//!
//! `U` is the specification's Section L2 bound in tariff units under
//! `ambyte-tariff/2`, computed over the compiler's own representation: one
//! Target IR intent and the Core type table that gives the read's maximum `M`.
//! Echo's ruling C008 fixes the domain (checks D1 to D7 below) and the
//! recurrence: the read's `5 + 1 × M`, then the comparison's 2, then the
//! guard's 1, each added in `executionOrder` with checked `u64` arithmetic.
//! Nothing here emits `U`; the value is not part of any artifact.

use crate::compiler::{CompilerError, CompilerErrorKind, CompilerStage};
use crate::core_ir::{
    resolved_core_type, CompareOp, CoreExpr, CoreModule, CorePredicate, CoreType,
    CORE_APPLICATION_INPUT_LOCAL_ID,
};
use crate::token::Span;

use super::{
    TargetIrIntent, TargetIrOrderEntry, TargetIrRequireFailure, TargetIrRequirement, TargetIrStep,
};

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
    /// D3: exactly one `echo.dpo@1.node-atom-read` step bound to a `Bytes` type.
    OneRead,
    /// D4: exactly one `==` requirement, terminal with an empty payload.
    OneEqualityRequirement,
    /// D5: operands and the read's input are the read binding or one input field.
    Operands,
    /// D6: `executionOrder` is exactly the read, then the requirement.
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
    let max = typed_read_domain(core, intent)?;
    [
        ChargedEvent::TypedAtomRead,
        ChargedEvent::Comparison,
        ChargedEvent::Guard,
    ]
    .into_iter()
    .try_fold(0u64, |sum, event| {
        let overflow = SemanticBoundError::Overflow { event };
        let contribution = match price(event)? {
            Price::Fixed(price) => price,
            Price::Read { lookup, per_byte } => per_byte
                .checked_mul(max)
                .and_then(|bytes| lookup.checked_add(bytes))
                .ok_or(overflow)?,
        };
        sum.checked_add(contribution).ok_or(overflow)
    })
}

fn price(event: ChargedEvent) -> Result<Price, SemanticBoundError> {
    AMBYTE_TARIFF_2
        .iter()
        .find(|(priced, _)| *priced == event)
        .map(|(_, price)| *price)
        .ok_or(SemanticBoundError::MissingPrice { event })
}

/// Check D1 to D7 and return the read's maximum `M`.
fn typed_read_domain(
    core: &CoreModule,
    intent: &TargetIrIntent,
) -> Result<u64, SemanticBoundError> {
    let refuse = |rule| Err(SemanticBoundError::UnsupportedConstruct { rule });
    if !intent.pure_bindings.is_empty() || !intent.external_action_requests.is_empty() {
        return refuse(BoundDomainRule::IntentFields);
    }
    if !intent.input_constraints.is_empty() {
        return refuse(BoundDomainRule::NoInputConstraints);
    }
    let [read] = intent.steps.as_slice() else {
        return refuse(BoundDomainRule::OneRead);
    };
    let Some(max) = read_maximum(core, read) else {
        return refuse(BoundDomainRule::OneRead);
    };
    let [requirement] = intent.requirements.as_slice() else {
        return refuse(BoundDomainRule::OneEqualityRequirement);
    };
    let Some((left, right)) = equality_operands(requirement) else {
        return refuse(BoundDomainRule::OneEqualityRequirement);
    };
    let is_read = |expr: &CoreExpr| is_local(expr, &read.binding.id);
    let operand = |expr: &CoreExpr| is_read(expr) || field_chain_depth(expr) == Some(1);
    if !(operand(left) && operand(right) && (is_read(left) || is_read(right)))
        || field_chain_depth(&read.input) != Some(1)
    {
        return refuse(BoundDomainRule::Operands);
    }
    if !is_read_then_requirement(intent.execution_order.as_deref(), read, requirement) {
        return refuse(BoundDomainRule::Order);
    }
    let basis_is_input_fields = intent
        .basis
        .as_ref()
        .and_then(field_chain_depth)
        .is_some_and(|depth| depth >= 1);
    if !is_read(&intent.result) || !basis_is_input_fields {
        return refuse(BoundDomainRule::ResultAndBasis);
    }
    Ok(max)
}

fn read_maximum(core: &CoreModule, read: &TargetIrStep) -> Option<u64> {
    if read.target_intrinsic != NODE_ATOM_READ {
        return None;
    }
    match resolved_core_type(core, &read.binding.ty)? {
        CoreType::Bytes {
            min: None | Some(0),
            max,
        } => Some(max),
        _ => None,
    }
}

fn equality_operands(requirement: &TargetIrRequirement) -> Option<(&CoreExpr, &CoreExpr)> {
    let TargetIrRequireFailure::Terminal { reason } = &requirement.on_failure else {
        return None;
    };
    match &requirement.predicate {
        CorePredicate::Compare {
            op: CompareOp::Eq,
            left,
            right,
        } if reason.payload.is_empty() => Some((left, right)),
        _ => None,
    }
}

fn is_read_then_requirement(
    order: Option<&[TargetIrOrderEntry]>,
    read: &TargetIrStep,
    requirement: &TargetIrRequirement,
) -> bool {
    matches!(
        order,
        Some([TargetIrOrderEntry::Instruction(first), TargetIrOrderEntry::Instruction(second)])
            if *first == read.id && *second == requirement.id
    )
}

fn is_local(expr: &CoreExpr, id: &str) -> bool {
    matches!(expr, CoreExpr::Local { reference } if reference.id == id)
}

/// The number of field projections over the intent input, or `None` when the
/// expression is not such a chain. The bare input has depth 0.
fn field_chain_depth(expr: &CoreExpr) -> Option<usize> {
    let mut depth = 0usize;
    let mut current = expr;
    while let CoreExpr::Field { base, .. } = current {
        depth = depth.checked_add(1)?;
        current = base;
    }
    is_local(current, CORE_APPLICATION_INPUT_LOCAL_ID).then_some(depth)
}

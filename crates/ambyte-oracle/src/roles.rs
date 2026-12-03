//! This module owns the static role checks of the typed-atom profile: checks S1 to S8 of rule P1 of the
//! specification (Section 1.5), and one inherited check of Section 2.2's step form, that a `require` carries
//! no name. Each check reads only the plan.
//!
//! A name has an evident kind when its binding step alone fixes the kind of its value: a constant has the
//! kind of its value, a typed atom read gives `Bytes`, `arith`, `cmp` and `has` give a first-profile value,
//! a slot read gives its declared type, and a loop index is a `U64`. Every other name has no evident kind: a
//! plan or function parameter, a fold accumulator, and the join of an `if`, a loop or a call. The checks do
//! not follow values through arguments, calls, joins or accumulators; a value that reaches a forbidden role
//! that way is decided where it fires.

use std::collections::BTreeMap;

use crate::ir::{CmpOp, KeyPart, Op, Program, Region, Site, Step, Ty, Value};

/// The static check of rule P1 that refused a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleCheck {
    /// Section 2.2's step form: a `require` binds no name, but this one carries one.
    NamedRequire,
    /// S1: a slot read or write declares the type `Bytes`.
    BytesSlotType,
    /// S2: a key expression names a value of evident kind `Bytes` or typed address.
    NewKindInKey,
    /// S3: the condition of a `require` or an `if` has evident kind `Bytes` or typed address.
    NewKindCondition,
    /// S4: the value of a write has evident kind `Bytes` or typed address.
    NewKindWritten,
    /// S7: an arithmetic operand has evident kind `Bytes` or typed address.
    NewKindArithmetic,
    /// S8: a loop without a fold returns a value of evident kind `Bytes` or typed address each round, or a
    /// list constant holds one.
    NewKindListElement,
    /// S5: the operand of a typed atom read has an evident kind other than typed address.
    NonAddressReadOperand,
    /// S6: an ordering comparison with an operand of evident kind `Bytes`, or any comparison with an operand
    /// of evident kind typed address.
    UnsupportedComparison,
}

/// A plan refused by one of the static role checks, at the site of the step that breaks it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleRefusal {
    /// The check that failed.
    pub check: RoleCheck,
    /// The site of the step that breaks it.
    pub site: Site,
}

/// The kind of a value, as far as the checks need it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Bytes,
    Address,
    FirstProfile,
}

/// The evident kind of each name in scope; `None` for a name with no evident kind.
type Scope = BTreeMap<String, Option<Kind>>;

/// Check a typed-atom plan against S1 to S8, in source order.
///
/// # Errors
///
/// [`RoleRefusal`] for the first step that breaks a check.
pub(crate) fn check(plan: &Program) -> Result<(), RoleRefusal> {
    let scope: Scope = plan.params.iter().map(|p| (p.clone(), None)).collect();
    region(&plan.body, scope).map(|_| ())
}

/// Check a region's steps in order, binding each step's name; return the scope at the region's end.
fn region(r: &Region, mut scope: Scope) -> Result<Scope, RoleRefusal> {
    for s in &r.steps {
        if !s.op.binds_name() && !s.name.is_empty() {
            return refuse(RoleCheck::NamedRequire, s).map(|()| scope);
        }
        step(s, &scope)?;
        // The evaluator's binding rule (`Op::binds_name`): every step but a `require`, under its name.
        if s.op.binds_name() {
            scope.insert(s.name.clone(), evident(&s.op));
        }
    }
    Ok(scope)
}

/// The evident kind of the name a step binds, if its binding step alone fixes it.
fn evident(op: &Op) -> Option<Kind> {
    match op {
        Op::Const(v) => Some(value_kind(v)),
        Op::ReadAtom { .. } => Some(Kind::Bytes),
        // A slot read of type `Bytes` never reaches here: S1 refuses the step before its name is bound.
        Op::Arith(..) | Op::Cmp(..) | Op::Has(_) | Op::Read(..) => Some(Kind::FirstProfile),
        Op::Fail(_)
        | Op::Require(_)
        | Op::If(..)
        | Op::Loop { .. }
        | Op::Call(..)
        | Op::Write { .. }
        | Op::RecordLit(_)
        | Op::Project(..)
        | Op::ListLen(_)
        | Op::ListAt(..)
        | Op::ScanEdges { .. } => None,
    }
}

fn value_kind(v: &Value) -> Kind {
    match v {
        Value::Bytes(_) => Kind::Bytes,
        Value::Address(_) => Kind::Address,
        Value::Unit
        | Value::I8(_)
        | Value::U64(_)
        | Value::Bool(_)
        | Value::Str(_)
        | Value::List(_)
        // The typed-atom profile refuses records at admission, before the role checks run.
        | Value::Record(_) => Kind::FirstProfile,
    }
}

fn kind_of(scope: &Scope, name: &str) -> Option<Kind> {
    scope.get(name).copied().flatten()
}

/// Whether `name` has evident kind `Bytes` or typed address.
fn new_kind(scope: &Scope, name: &str) -> bool {
    matches!(kind_of(scope, name), Some(Kind::Bytes | Kind::Address))
}

/// Whether a value is, or is a list that holds, a `Bytes` value or a typed address.
fn holds_new_kind(v: &Value) -> bool {
    match v {
        Value::List(items) => items.iter().any(holds_new_kind),
        other => value_kind(other) != Kind::FirstProfile,
    }
}

/// S1, S2 and S4 for a slot step: its declared type, its key's names and a written value.
fn slot(
    s: &Step,
    scope: &Scope,
    key: &[KeyPart],
    ty: Option<Ty>,
    written: Option<&str>,
) -> Result<(), RoleRefusal> {
    if ty == Some(Ty::Bytes) {
        return refuse(RoleCheck::BytesSlotType, s);
    }
    if key
        .iter()
        .any(|part| matches!(part, KeyPart::Ref(name) if new_kind(scope, name)))
    {
        return refuse(RoleCheck::NewKindInKey, s);
    }
    if written.is_some_and(|name| new_kind(scope, name)) {
        return refuse(RoleCheck::NewKindWritten, s);
    }
    Ok(())
}

fn refuse(check: RoleCheck, s: &Step) -> Result<(), RoleRefusal> {
    Err(RoleRefusal {
        check,
        site: s.site,
    })
}

/// The checks for one step, and for the regions nested in it.
fn step(s: &Step, scope: &Scope) -> Result<(), RoleRefusal> {
    match &s.op {
        Op::Cmp(op, a, b) => {
            let ordering = matches!(op, CmpOp::Lt | CmpOp::Le);
            let unsupported = |name: &str| match kind_of(scope, name) {
                Some(Kind::Address) => true,
                Some(Kind::Bytes) => ordering,
                _ => false,
            };
            if unsupported(a) || unsupported(b) {
                return refuse(RoleCheck::UnsupportedComparison, s);
            }
            Ok(())
        }
        Op::ReadAtom { address, .. } => match kind_of(scope, address) {
            None | Some(Kind::Address) => Ok(()),
            Some(_) => refuse(RoleCheck::NonAddressReadOperand, s),
        },
        Op::Read(key, ty) => slot(s, scope, key, Some(*ty), None),
        Op::Has(key) => slot(s, scope, key, None, None),
        Op::Write { key, value, ty, .. } => slot(s, scope, key, Some(*ty), Some(value)),
        Op::Require(c) if new_kind(scope, c) => refuse(RoleCheck::NewKindCondition, s),
        Op::Arith(_, _, a, b) if new_kind(scope, a) || new_kind(scope, b) => {
            refuse(RoleCheck::NewKindArithmetic, s)
        }
        Op::Const(v) if matches!(v, Value::List(_)) && holds_new_kind(v) => {
            refuse(RoleCheck::NewKindListElement, s)
        }
        Op::If(c, _, _) if new_kind(scope, c) => refuse(RoleCheck::NewKindCondition, s),
        Op::If(_, then, orelse) => {
            region(then, scope.clone())?;
            region(orelse, scope.clone()).map(|_| ())
        }
        Op::Loop {
            index, body, fold, ..
        } => {
            let mut inner = scope.clone();
            inner.insert(index.clone(), Some(Kind::FirstProfile));
            if let Some(f) = fold {
                inner.insert(f.acc.clone(), None);
            }
            let end = region(body, inner)?;
            let collects_new_kind =
                fold.is_none() && body.result.as_deref().is_some_and(|r| new_kind(&end, r));
            if collects_new_kind {
                return refuse(RoleCheck::NewKindListElement, s);
            }
            Ok(())
        }
        Op::Call(function, _) => {
            let params = function.params.iter().map(|p| (p.clone(), None)).collect();
            region(&function.body, params).map(|_| ())
        }
        // Effect-profile steps: the typed-atom profile refuses them at admission, before these checks.
        Op::Const(_)
        | Op::Arith(..)
        | Op::Fail(_)
        | Op::Require(_)
        | Op::RecordLit(_)
        | Op::Project(..)
        | Op::ListLen(_)
        | Op::ListAt(..)
        | Op::ScanEdges { .. } => Ok(()),
    }
}

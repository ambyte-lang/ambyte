//! This module owns an effect intent's `effectBound` and `effectKeys` (Echo ruling C022; the
//! `ambyte-tariff/3` decision, `docs/design/ambyte-tariff-3-decision.md`).
//!
//! `U` is computed over the Core intent, one event per Core node, which the Target IR keeps one to one:
//! each Core expression node, predicate node, effect, `require`, branch and loop round is one event,
//! charged `5 + t` for the logical bytes `t` it touches (Tables 1 and 2 of the decision). Reading a local
//! is not an event. Reads are taken at their maximum, a loop at its bound, a branch at its costliest arm.
//!
//! The key declaration is built from the adapter's templates for each effect the intent calls. A template's
//! `input` path is a path into the effect's input value; it is rewritten through the input expression into
//! a path into the invocation input, and refused when it reaches a value computed from graph data.
//!
//! A source helper call is a call-overhead event plus the helper's body, priced once at its parameter
//! types' maxima (Table 2: "the callee body of a call is charged as its own events"). A fold is its initial
//! value plus, for each of its `bound` rounds, a loop-round event, a call-overhead event and the step
//! helper's body. A match is its scrutinee, a selection event touching the scrutinee, and its costliest
//! arm. A variant is built like a record literal. Any other call (a prelude operation or a target pure
//! intrinsic) is one event touching its operands and its result, each at its type's maximum. An attempt is
//! its call plus a guard event, as a `require` is.
//!
//! Both fields are emitted only for an intent whose every effect has adapter key templates; an intent with
//! no effect, or none with templates, carries neither. Constructs this calculation does not price (an
//! external action, input constraints) are refused rather than priced as zero.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::{expression_type_coordinate, CoreModule, CoreType, TargetPureFunctionFact};
use crate::canonical::{encode_canonical_cbor, CanonicalValue};
use crate::core_ir::{
    resolved_core_type, CoreBlock, CoreBound, CoreExpr, CoreIntent, CoreNode,
    CoreObstructionReason, CorePredicate, CorePureBlock, CoreRequireFailureArm, CoreValue,
    LocalRef, CORE_APPLICATION_INPUT_LOCAL_ID,
};
use crate::effect_keys::{EffectKeyComponent, EffectKeyTemplate, MAX_KEY_TEMPLATES};

/// The tariff `effectBound` is counted in.
pub const EFFECT_TARIFF: &str = "ambyte-tariff/3";
/// The lookup fee `a` and byte price `b` of `ambyte-tariff/3`.
const A: u64 = 5;
/// Echo's limit on a key declaration's canonical bytes (C019 rule 2).
const MAX_DECLARATION_BYTES: usize = 65_536;
/// Deepest type or expression nesting this calculation follows.
const MAX_DEPTH: usize = 64;

/// An intent's static bound under `ambyte-tariff/3`, in the `constant` form of C022.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectBound {
    pub tariff: String,
    pub units: u64,
}

/// What the adapter says about one effect: whether it writes, and its key templates.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EffectKeyFact {
    pub writes: bool,
    pub key_templates: Option<Vec<EffectKeyTemplate>>,
}

/// Why an effect intent gets no bound or declaration. The build fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectBoundError {
    /// A construct this calculation does not price.
    Unsupported(String),
    /// A value whose size has no static maximum.
    Unsized(String),
    /// Checked arithmetic overflowed.
    Overflow,
    /// Some effects of the intent have key templates and some do not.
    PartialKeyTemplates(String),
    /// A key template path does not trace to the invocation input.
    KeyPath(String),
    /// The declaration exceeds C019's template or byte limit.
    DeclarationTooLarge,
}

impl std::fmt::Display for EffectBoundError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(what) => write!(f, "effect bound: unsupported construct {what}"),
            Self::Unsized(what) => write!(f, "effect bound: {what} has no static maximum size"),
            Self::Overflow => write!(f, "effect bound: overflow"),
            Self::PartialKeyTemplates(effect) => write!(
                f,
                "effect bound: effect {effect} has no key templates while others do"
            ),
            Self::KeyPath(what) => write!(
                f,
                "effect keys: {what} does not trace to the invocation input"
            ),
            Self::DeclarationTooLarge => write!(f, "effect keys: declaration over C019's limits"),
        }
    }
}

type Result<T> = std::result::Result<T, EffectBoundError>;

fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or(EffectBoundError::Overflow)
}

fn event(t: u64) -> Result<u64> {
    add(A, t)
}

/// A value's static maximum: logical bytes, kept per field and per item.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Shape {
    /// The result of an expression that never returns, such as `fail`: the identity of `join`, so a
    /// terminal-failure arm keeps the other arm's shape (ambyte-lang/ambyte#472).
    Never,
    Leaf(u64),
    Record(BTreeMap<String, Shape>),
    List {
        max: u64,
        item: Box<Shape>,
    },
}

impl Shape {
    fn bytes(&self) -> Result<u64> {
        match self {
            Shape::Never => Ok(0),
            Shape::Leaf(n) => Ok(*n),
            Shape::Record(fields) => fields.values().try_fold(0, |acc, f| add(acc, f.bytes()?)),
            Shape::List { max, item } => max
                .checked_mul(item.bytes()?)
                .ok_or(EffectBoundError::Overflow),
        }
    }

    fn join(&self, other: &Shape) -> Result<Shape> {
        Ok(match (self, other) {
            (Shape::Never, x) | (x, Shape::Never) => x.clone(),
            (Shape::Record(a), Shape::Record(b)) if a.keys().eq(b.keys()) => Shape::Record(
                a.iter()
                    .zip(b.values())
                    .map(|((k, x), y)| Ok((k.clone(), x.join(y)?)))
                    .collect::<Result<_>>()?,
            ),
            (Shape::List { max: m, item: x }, Shape::List { max: n, item: y }) => Shape::List {
                max: (*m).max(*n),
                item: Box::new(x.join(y)?),
            },
            (a, b) => Shape::Leaf(a.bytes()?.max(b.bytes()?)),
        })
    }
}

fn int_width(width: &str) -> Option<u64> {
    let bits: u64 = width.get(1..)?.parse().ok()?;
    bits.is_multiple_of(8).then_some(bits / 8)
}

fn type_shape(core: &CoreModule, coordinate: &str, depth: usize) -> Result<Shape> {
    if depth > MAX_DEPTH {
        return Err(EffectBoundError::Unsized(coordinate.to_owned()));
    }
    let child = |ty: &str| type_shape(core, ty, depth + 1);
    let ty = resolved_core_type(core, coordinate)
        .ok_or_else(|| EffectBoundError::Unsized(coordinate.to_owned()))?;
    Ok(match ty {
        CoreType::Bool => Shape::Leaf(1),
        CoreType::Unit => Shape::Leaf(0),
        CoreType::Int { width } => {
            Shape::Leaf(int_width(&width).ok_or_else(|| EffectBoundError::Unsized(width.clone()))?)
        }
        // Text is measured in bytes: at most four per character.
        CoreType::String { max, .. } => {
            Shape::Leaf(max.checked_mul(4).ok_or(EffectBoundError::Overflow)?)
        }
        CoreType::Bytes { max, .. } => Shape::Leaf(max),
        CoreType::Nominal { representation, .. } => child(&representation)?,
        CoreType::Record { fields } => Shape::Record(
            fields
                .iter()
                .map(|(k, ty)| Ok((k.clone(), child(ty)?)))
                .collect::<Result<_>>()?,
        ),
        CoreType::List { item, max } => Shape::List {
            max,
            item: Box::new(child(&item)?),
        },
        CoreType::Option { item } => Shape::Leaf(child(&item)?.bytes()?),
        CoreType::Variant { cases } => Shape::Leaf(cases.values().try_fold(0, |acc, ty| {
            Ok::<u64, EffectBoundError>(acc.max(match ty {
                Some(ty) => child(ty)?.bytes()?,
                None => 0,
            }))
        })?),
        CoreType::Map { .. }
        | CoreType::CapabilityRef { .. }
        | CoreType::ExternalActionRequest { .. } => {
            return Err(EffectBoundError::Unsized(coordinate.to_owned()))
        }
    })
}

/// Compute an effect intent's bound and key declaration. `Ok(None)` when the intent calls no effect or
/// none of its effects has adapter key templates.
///
/// # Errors
/// [`EffectBoundError`] when the intent is an effect program under the Ambyte profile (some effect has
/// templates) and the bound or the declaration cannot be established.
pub(crate) fn effect_profile(
    core: &CoreModule,
    pure_functions: &[TargetPureFunctionFact],
    intent: &CoreIntent,
    effects: &BTreeMap<String, EffectKeyFact>,
) -> Result<Option<(EffectBound, Vec<u8>)>> {
    let mut called = Vec::new();
    collect_effects(&intent.body, &mut called);
    if called.is_empty() {
        return Ok(None);
    }
    let with_templates = called
        .iter()
        .filter(|e| effects.get(**e).is_some_and(|f| f.key_templates.is_some()))
        .count();
    if with_templates == 0 {
        return Ok(None);
    }
    if let Some(missing) = called
        .iter()
        .find(|e| effects.get(**e).is_none_or(|f| f.key_templates.is_none()))
    {
        return Err(EffectBoundError::PartialKeyTemplates((*missing).to_owned()));
    }
    if !intent.input_constraints.is_empty() {
        return Err(EffectBoundError::Unsupported("input constraints".into()));
    }
    let cache = RefCell::new(BTreeMap::new());
    let mut scope = Scope::new();
    declare_block(&intent.body, &mut scope, 0);
    let meter = Meter {
        core,
        pure_functions,
        effects,
        scope,
        cache: &cache,
        visiting: Vec::new(),
    };
    let units = meter.block(&intent.body, 0)?;
    let declaration = declaration(core, intent, effects)?;
    Ok(Some((
        EffectBound {
            tariff: EFFECT_TARIFF.to_owned(),
            units,
        },
        declaration,
    )))
}

fn collect_effects<'a>(block: &'a CoreBlock, out: &mut Vec<&'a str>) {
    for node in &block.nodes {
        match node {
            CoreNode::Effect { effect, .. } => out.push(effect),
            CoreNode::For { body, .. } => collect_effects(body, out),
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } => {
                collect_effects(then_block, out);
                collect_effects(else_block, out);
            }
            _ => {}
        }
    }
}

type Scope<'a> = BTreeMap<&'a str, &'a LocalRef>;

/// Every local a block declares, at any depth, so a call's result type can be read off its operands.
fn declare_block<'a>(block: &'a CoreBlock, scope: &mut Scope<'a>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    for local in &block.locals {
        scope.insert(&local.id, local);
    }
    for node in &block.nodes {
        match node {
            CoreNode::Let { binding, value } => {
                scope.insert(&binding.id, binding);
                declare_expr(value, scope, depth + 1);
            }
            CoreNode::Attempt {
                binding,
                value,
                failure_map,
            } => {
                scope.insert(&binding.id, binding);
                declare_expr(value, scope, depth + 1);
                for reason in failure_map.values() {
                    for field in reason.payload.values() {
                        declare_expr(field, scope, depth + 1);
                    }
                }
            }
            CoreNode::Require { arm, .. } => {
                let (CoreRequireFailureArm::Terminal { reason }
                | CoreRequireFailureArm::ContinueObstructed { reason }) = arm;
                for field in reason.payload.values() {
                    declare_expr(field, scope, depth + 1);
                }
            }
            CoreNode::Effect {
                binding,
                input,
                obstruction_map,
                ..
            } => {
                scope.insert(&binding.id, binding);
                declare_expr(input, scope, depth + 1);
                for arm in obstruction_map.values() {
                    scope.insert(&arm.binder.id, &arm.binder);
                    for field in arm.payload.values() {
                        declare_expr(field, scope, depth + 1);
                    }
                }
            }
            CoreNode::For {
                binder, iter, body, ..
            } => {
                scope.insert(&binder.id, binder);
                declare_expr(iter, scope, depth + 1);
                declare_block(body, scope, depth + 1);
            }
            CoreNode::Branch {
                binding,
                then_block,
                else_block,
                ..
            } => {
                if let Some(binding) = binding {
                    scope.insert(&binding.id, binding);
                }
                declare_block(then_block, scope, depth + 1);
                declare_block(else_block, scope, depth + 1);
            }
            CoreNode::ExternalActionRequest { .. } => {}
        }
    }
    declare_expr(&block.result, scope, depth + 1);
}

/// Match binders, which only expressions declare.
fn declare_expr<'a>(expr: &'a CoreExpr, scope: &mut Scope<'a>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    let mut go = |e: &'a CoreExpr| declare_expr(e, scope, depth + 1);
    match expr {
        CoreExpr::Match { scrutinee, arms } => {
            go(scrutinee);
            for arm in arms {
                go(&arm.body);
            }
            for arm in arms {
                if let Some(binder) = &arm.binder {
                    scope.insert(&binder.id, binder);
                }
            }
        }
        CoreExpr::Variant {
            payload: Some(p), ..
        } => go(p),
        CoreExpr::Fold { initial, .. } => go(initial),
        CoreExpr::Record { fields } => fields.values().for_each(go),
        CoreExpr::OrderedRecord { fields } => fields.iter().for_each(|(_, v)| go(v)),
        CoreExpr::List { values } | CoreExpr::Call { args: values, .. } => {
            values.iter().for_each(go);
        }
        CoreExpr::Field { base, .. } => go(base),
        CoreExpr::If {
            then_value,
            else_value,
            ..
        } => {
            go(then_value);
            go(else_value);
        }
        CoreExpr::Local { .. }
        | CoreExpr::Const(_)
        | CoreExpr::Fail { .. }
        | CoreExpr::Variant { payload: None, .. } => {}
    }
}

struct Meter<'a> {
    core: &'a CoreModule,
    pure_functions: &'a [TargetPureFunctionFact],
    effects: &'a BTreeMap<String, EffectKeyFact>,
    /// The locals in scope of the body being priced.
    scope: Scope<'a>,
    /// Each source helper's body bound, priced once.
    cache: &'a RefCell<BTreeMap<String, u64>>,
    /// The helpers being priced, innermost last; a cycle is refused.
    visiting: Vec<&'a str>,
}

impl<'a> Meter<'a> {
    /// The shape of an expression's value, from its type coordinate.
    fn typed_shape(&self, expr: &CoreExpr, what: &str) -> Result<Shape> {
        let coordinate =
            expression_type_coordinate(self.core, self.pure_functions, expr, &self.scope)
                .ok_or_else(|| EffectBoundError::Unsized(what.to_owned()))?;
        type_shape(self.core, &coordinate, 0)
    }

    /// The source helper a callee names, if any.
    fn helper(&self, callee: &str) -> Option<(&'a str, &'a crate::core_ir::CoreFunction)> {
        let name = callee
            .strip_prefix(self.core.coordinate.as_str())?
            .strip_prefix('.')?;
        self.core
            .functions
            .get_key_value(name)
            .map(|(k, v)| (k.as_str(), v))
    }

    /// The bound of one evaluation of a source helper's body, its parameters at their types' maxima.
    fn helper_body(&self, callee: &str) -> Result<u64> {
        let (name, function) = self
            .helper(callee)
            .ok_or_else(|| EffectBoundError::Unsupported(format!("call {callee}")))?;
        if let Some(units) = self.cache.borrow().get(name) {
            return Ok(*units);
        }
        if self.visiting.contains(&name) || self.visiting.len() >= MAX_DEPTH {
            return Err(EffectBoundError::Unsupported(format!(
                "recursive or deep call {callee}"
            )));
        }
        let mut scope = Scope::new();
        for local in function.params.iter().chain(&function.body.locals) {
            scope.insert(&local.id, local);
        }
        declare_pure_block(&function.body, &mut scope);
        let mut visiting = self.visiting.clone();
        visiting.push(name);
        let inner = Meter {
            core: self.core,
            pure_functions: self.pure_functions,
            effects: self.effects,
            scope,
            cache: self.cache,
            visiting,
        };
        let mut units = 0;
        for binding in &function.body.bindings {
            units = add(units, inner.expr(&binding.value, 0)?.0)?;
        }
        units = add(units, inner.expr(&function.body.result, 0)?.0)?;
        self.cache.borrow_mut().insert(name.to_owned(), units);
        Ok(units)
    }

    fn local_shape(&self, local: &LocalRef) -> Result<Shape> {
        type_shape(self.core, &local.ty, 0)
    }

    fn block(&self, block: &CoreBlock, depth: usize) -> Result<u64> {
        let mut total = 0;
        for node in &block.nodes {
            total = add(total, self.node(node, depth)?)?;
        }
        add(total, self.expr(&block.result, depth)?.0)
    }

    fn node(&self, node: &CoreNode, depth: usize) -> Result<u64> {
        Ok(match node {
            CoreNode::Let { value, .. } => self.expr(value, depth)?.0,
            // The predicate and the guard, then, on the failing path, the reason's payload fields in
            // key order (the order Core keeps and Echo's judgment evaluates them in).
            CoreNode::Require { predicate, arm } => {
                let (CoreRequireFailureArm::Terminal { reason }
                | CoreRequireFailureArm::ContinueObstructed { reason }) = arm;
                add(
                    add(self.predicate(predicate, depth)?, event(1)?)?,
                    self.payload(reason, depth)?,
                )?
            }
            // The read or write, then, on a failing path, the costliest arm's payload fields
            // (flyingrobots/amblicit#448), as an `attempt` adds its costliest failure arm's: at most
            // one arm runs.
            CoreNode::Effect {
                binding,
                effect,
                input,
                obstruction_map,
            } => {
                let (charge, input_shape) = self.expr(input, depth)?;
                let writes = self.effects.get(effect).is_some_and(|f| f.writes);
                // A read touches what it delivers (at most its output type); a write the whole value it
                // stores.
                let touched = if writes {
                    input_shape.bytes()?
                } else {
                    self.local_shape(binding)?.bytes()?
                };
                let mut arm = 0;
                for obstruction in obstruction_map.values() {
                    arm = arm.max(self.fields(&obstruction.payload, depth)?);
                }
                add(add(charge, event(touched)?)?, arm)?
            }
            CoreNode::Branch {
                predicate,
                then_block,
                else_block,
                ..
            } => {
                let arms = self
                    .block(then_block, depth + 1)?
                    .max(self.block(else_block, depth + 1)?);
                add(add(self.predicate(predicate, depth)?, event(1)?)?, arms)?
            }
            CoreNode::For {
                iter, bound, body, ..
            } => {
                let CoreBound::Literal(rounds) = bound else {
                    return Err(EffectBoundError::Unsupported(
                        "a loop bound by coordinate".into(),
                    ));
                };
                let per_round = add(event(0)?, self.block(body, depth + 1)?)?;
                add(
                    self.expr(iter, depth)?.0,
                    per_round
                        .checked_mul(*rounds)
                        .ok_or(EffectBoundError::Overflow)?,
                )?
            }
            // The call, then a guard on its outcome, as a `require` is charged, then the costliest
            // failure arm's payload: at most one arm runs.
            CoreNode::Attempt {
                value, failure_map, ..
            } => {
                let mut arm = 0;
                for reason in failure_map.values() {
                    arm = arm.max(self.payload(reason, depth)?);
                }
                add(add(self.expr(value, depth)?.0, event(1)?)?, arm)?
            }
            CoreNode::ExternalActionRequest { .. } => {
                return Err(EffectBoundError::Unsupported("external action".into()))
            }
        })
    }

    /// A failure reason's payload: each field's expression, in key order. Under `ambyte-tariff/3` the
    /// reason envelope is no event (the decision's "Payload fields" rule), unlike `fold_work`'s
    /// warp-core meter, which also charges building and encoding it.
    fn payload(&self, reason: &CoreObstructionReason, depth: usize) -> Result<u64> {
        self.fields(&reason.payload, depth)
    }

    /// Payload fields, each expression in key order.
    fn fields(&self, payload: &BTreeMap<String, CoreExpr>, depth: usize) -> Result<u64> {
        let mut total = 0;
        for value in payload.values() {
            total = add(total, self.expr(value, depth + 1)?.0)?;
        }
        Ok(total)
    }

    fn predicate(&self, predicate: &CorePredicate, depth: usize) -> Result<u64> {
        if depth > MAX_DEPTH {
            return Err(EffectBoundError::Unsupported("nesting".into()));
        }
        Ok(match predicate {
            // A literal condition is a constant Bool.
            CorePredicate::True | CorePredicate::False => event(1)?,
            CorePredicate::Not(inner) => add(self.predicate(inner, depth + 1)?, event(2)?)?,
            CorePredicate::All(items) | CorePredicate::Any(items) => {
                let mut total = event(add(
                    u64::try_from(items.len()).map_err(|_| EffectBoundError::Overflow)?,
                    1,
                )?)?;
                for item in items {
                    total = add(total, self.predicate(item, depth + 1)?)?;
                }
                total
            }
            CorePredicate::Compare { left, right, .. } => {
                let (lc, ls) = self.expr(left, depth + 1)?;
                let (rc, rs) = self.expr(right, depth + 1)?;
                add(
                    add(lc, rc)?,
                    event(add(add(ls.bytes()?, rs.bytes()?)?, 1)?)?,
                )?
            }
        })
    }

    /// An expression's bound and its value's shape.
    fn expr(&self, expr: &CoreExpr, depth: usize) -> Result<(u64, Shape)> {
        if depth > MAX_DEPTH {
            return Err(EffectBoundError::Unsupported("nesting".into()));
        }
        let unsupported = |what: &str| Err(EffectBoundError::Unsupported(what.to_owned()));
        Ok(match expr {
            CoreExpr::Local { reference } => (0, self.local_shape(reference)?),
            CoreExpr::Const(value) => {
                let shape = Shape::Leaf(match value {
                    CoreValue::Null => 0,
                    CoreValue::Bool(_) => 1,
                    CoreValue::Int { width, .. } => {
                        int_width(width).ok_or_else(|| EffectBoundError::Unsized(width.clone()))?
                    }
                    CoreValue::String(s) => {
                        u64::try_from(s.len()).map_err(|_| EffectBoundError::Overflow)?
                    }
                    CoreValue::Bytes(b) => {
                        u64::try_from(b.len()).map_err(|_| EffectBoundError::Overflow)?
                    }
                });
                (event(shape.bytes()?)?, shape)
            }
            CoreExpr::Field { base, field } => {
                let (charge, shape) = self.expr(base, depth + 1)?;
                let Shape::Record(fields) = &shape else {
                    return Err(EffectBoundError::Unsized(format!(".{field}")));
                };
                let part = fields
                    .get(field)
                    .cloned()
                    .ok_or_else(|| EffectBoundError::Unsized(format!(".{field}")))?;
                let t = add(shape.bytes()?, part.bytes()?)?;
                (add(charge, event(t)?)?, part)
            }
            CoreExpr::Record { fields } => self.record(fields.iter(), depth)?,
            CoreExpr::OrderedRecord { fields } => {
                self.record(fields.iter().map(|(k, v)| (k, v)), depth)?
            }
            CoreExpr::List { values } => {
                // The item shape starts from the first element, so records and lists keep theirs.
                let mut charge = 0;
                let mut item: Option<Shape> = None;
                for value in values {
                    let (c, s) = self.expr(value, depth + 1)?;
                    charge = add(charge, c)?;
                    item = Some(match item {
                        None => s,
                        Some(joined) => joined.join(&s)?,
                    });
                }
                let item = item.unwrap_or(Shape::Leaf(0));
                let shape = Shape::List {
                    max: u64::try_from(values.len()).map_err(|_| EffectBoundError::Overflow)?,
                    item: Box::new(item),
                };
                (add(charge, event(shape.bytes()?)?)?, shape)
            }
            CoreExpr::Call { callee, args, .. } if callee == "core.list.length" => {
                let [list] = args.as_slice() else {
                    return unsupported("core.list.length arity");
                };
                (
                    add(self.expr(list, depth + 1)?.0, event(8)?)?,
                    Shape::Leaf(8),
                )
            }
            CoreExpr::Call { callee, args, .. } if callee == "core.list.at" => {
                let [list, index] = args.as_slice() else {
                    return unsupported("core.list.at arity");
                };
                let (lc, ls) = self.expr(list, depth + 1)?;
                let (ic, is) = self.expr(index, depth + 1)?;
                let Shape::List { item, .. } = ls else {
                    return Err(EffectBoundError::Unsized("core.list.at operand".into()));
                };
                let t = add(is.bytes()?, item.bytes()?)?;
                (add(add(lc, ic)?, event(t)?)?, *item)
            }
            CoreExpr::Call { callee, args, .. } => self.call(expr, callee, args, depth)?,
            CoreExpr::If {
                predicate,
                then_value,
                else_value,
            } => {
                let (tc, ts) = self.expr(then_value, depth + 1)?;
                let (ec, es) = self.expr(else_value, depth + 1)?;
                let charge = add(
                    add(self.predicate(predicate, depth + 1)?, event(1)?)?,
                    tc.max(ec),
                )?;
                (charge, ts.join(&es)?)
            }
            CoreExpr::Fail { .. } => (event(0)?, Shape::Never),
            CoreExpr::Variant { .. } | CoreExpr::Fold { .. } | CoreExpr::Match { .. } => {
                self.composite(expr, depth)?
            }
        })
    }

    /// A call: a source helper (call overhead plus its body) or any other call (one event).
    fn call(
        &self,
        expr: &CoreExpr,
        callee: &str,
        args: &[CoreExpr],
        depth: usize,
    ) -> Result<(u64, Shape)> {
        if self.helper(callee).is_some() {
            let mut charge = event(0)?;
            for arg in args {
                charge = add(charge, self.expr(arg, depth + 1)?.0)?;
            }
            let (_, function) = self
                .helper(callee)
                .ok_or_else(|| EffectBoundError::Unsupported(format!("call {callee}")))?;
            let shape = type_shape(self.core, &function.return_type, 0)?;
            return Ok((add(charge, self.helper_body(callee)?)?, shape));
        }
        // A prelude operation or a target pure intrinsic: one event over its operands and result.
        {
            let mut charge = 0;
            let mut touched = 0;
            for arg in args {
                let (c, s) = self.expr(arg, depth + 1)?;
                charge = add(charge, c)?;
                touched = add(touched, s.bytes()?)?;
            }
            let shape = self.typed_shape(expr, &format!("call {callee}"))?;
            touched = add(touched, shape.bytes()?)?;
            Ok((add(charge, event(touched)?)?, shape))
        }
    }

    /// A variant, fold or match.
    fn composite(&self, expr: &CoreExpr, depth: usize) -> Result<(u64, Shape)> {
        Ok(match expr {
            // Built like a record literal: the value built.
            CoreExpr::Variant { ty, payload, .. } => {
                let charge = match payload {
                    Some(p) => self.expr(p, depth + 1)?.0,
                    None => 0,
                };
                let shape = type_shape(self.core, ty, 0)?;
                (add(charge, event(shape.bytes()?)?)?, shape)
            }
            CoreExpr::Fold {
                initial,
                step,
                bound,
                state_type,
            } => {
                let (charge, _) = self.expr(initial, depth + 1)?;
                // A loop round and a call overhead, then the step's body.
                let round = add(event(0)?, add(event(0)?, self.helper_body(step)?)?)?;
                let rounds = round
                    .checked_mul(*bound)
                    .ok_or(EffectBoundError::Overflow)?;
                (add(charge, rounds)?, type_shape(self.core, state_type, 0)?)
            }
            CoreExpr::Match { scrutinee, arms } => {
                let (charge, scrutinee_shape) = self.expr(scrutinee, depth + 1)?;
                let mut costliest = 0;
                let mut shape: Option<Shape> = None;
                for arm in arms {
                    let (c, s) = self.expr(&arm.body, depth + 1)?;
                    costliest = costliest.max(c);
                    shape = Some(match shape {
                        Some(previous) => previous.join(&s)?,
                        None => s,
                    });
                }
                let selection = event(scrutinee_shape.bytes()?)?;
                (
                    add(add(charge, selection)?, costliest)?,
                    shape.unwrap_or(Shape::Leaf(0)),
                )
            }
            _ => return Err(EffectBoundError::Unsupported("expression".into())),
        })
    }

    fn record<'e>(
        &self,
        fields: impl Iterator<Item = (&'e String, &'e CoreExpr)>,
        depth: usize,
    ) -> Result<(u64, Shape)> {
        let mut charge = 0;
        let mut shapes = BTreeMap::new();
        for (name, value) in fields {
            let (c, s) = self.expr(value, depth + 1)?;
            charge = add(charge, c)?;
            shapes.insert(name.clone(), s);
        }
        let shape = Shape::Record(shapes);
        Ok((add(charge, event(shape.bytes()?)?)?, shape))
    }
}

/// The intent's C019 declaration `{"keys": [template, ..]}`, in effect order, duplicates dropped.
fn declaration(
    core: &CoreModule,
    intent: &CoreIntent,
    effects: &BTreeMap<String, EffectKeyFact>,
) -> Result<Vec<u8>> {
    let mut lets = BTreeMap::new();
    let mut templates: Vec<EffectKeyTemplate> = Vec::new();
    walk_keys(core, &intent.body, effects, &mut lets, &mut templates)?;
    if templates.len() > MAX_KEY_TEMPLATES {
        return Err(EffectBoundError::DeclarationTooLarge);
    }
    let value = CanonicalValue::Map(vec![(
        CanonicalValue::Text("keys".into()),
        CanonicalValue::Array(
            templates
                .iter()
                .map(EffectKeyTemplate::to_canonical)
                .collect(),
        ),
    )]);
    let bytes = encode_canonical_cbor(&value).map_err(|_| EffectBoundError::DeclarationTooLarge)?;
    if bytes.len() > MAX_DECLARATION_BYTES {
        return Err(EffectBoundError::DeclarationTooLarge);
    }
    Ok(bytes)
}

fn walk_keys<'a>(
    core: &CoreModule,
    block: &'a CoreBlock,
    effects: &BTreeMap<String, EffectKeyFact>,
    lets: &mut BTreeMap<&'a str, &'a CoreExpr>,
    out: &mut Vec<EffectKeyTemplate>,
) -> Result<()> {
    for node in &block.nodes {
        match node {
            CoreNode::Let { binding, value } => {
                lets.insert(&binding.id, value);
            }
            CoreNode::Effect { effect, input, .. } => {
                let templates = effects
                    .get(effect)
                    .and_then(|f| f.key_templates.as_ref())
                    .ok_or_else(|| EffectBoundError::PartialKeyTemplates(effect.clone()))?;
                for template in templates {
                    let rewritten = rewrite(core, template, input, lets)?;
                    if !out.contains(&rewritten) {
                        out.push(rewritten);
                    }
                }
            }
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } => {
                walk_keys(core, then_block, effects, &mut lets.clone(), out)?;
                walk_keys(core, else_block, effects, &mut lets.clone(), out)?;
            }
            CoreNode::For { body, .. } => walk_keys(core, body, effects, &mut lets.clone(), out)?,
            _ => {}
        }
    }
    Ok(())
}

fn rewrite(
    core: &CoreModule,
    template: &EffectKeyTemplate,
    input: &CoreExpr,
    lets: &BTreeMap<&str, &CoreExpr>,
) -> Result<EffectKeyTemplate> {
    let env = Env {
        lets: lets.clone(),
        call: None,
    };
    let component = |c: &EffectKeyComponent| -> Result<EffectKeyComponent> {
        match c {
            EffectKeyComponent::Constant(_) => Ok(c.clone()),
            EffectKeyComponent::Input(path) => trace(core, input, path, &env, 0)
                .map(EffectKeyComponent::Input)
                .map_err(|_| EffectBoundError::KeyPath(format!("input path {}", path.join(".")))),
        }
    };
    let rewritten = EffectKeyTemplate {
        mode: template.mode,
        warp: component(&template.warp)?,
        class: template.class,
        local: template.local.as_ref().map(component).transpose()?,
        sub: template.sub.as_ref().map(component).transpose()?,
    };
    rewritten
        .validate()
        .map_err(|e| EffectBoundError::KeyPath(e.0))?;
    Ok(rewritten)
}

/// The bindings visible where a traced expression sits: the intent's lets, or a source helper's bindings
/// and its parameters, which resolve to the caller's arguments in the caller's environment.
struct Env<'e> {
    lets: BTreeMap<&'e str, &'e CoreExpr>,
    call: Option<(&'e [LocalRef], &'e [CoreExpr], &'e Env<'e>)>,
}

/// The invocation-input path that `path` into the value of `expr` reaches. A source helper call is
/// followed into the helper's result, its parameters resolving to the call's arguments.
fn trace<'e>(
    core: &'e CoreModule,
    expr: &'e CoreExpr,
    path: &[String],
    env: &Env<'e>,
    depth: usize,
) -> Result<Vec<String>> {
    let refused = || EffectBoundError::KeyPath(format!("input path {}", path.join(".")));
    if depth > MAX_DEPTH {
        return Err(refused());
    }
    match expr {
        CoreExpr::Record { fields } => {
            let (first, rest) = path.split_first().ok_or_else(refused)?;
            trace(
                core,
                fields.get(first).ok_or_else(refused)?,
                rest,
                env,
                depth + 1,
            )
        }
        CoreExpr::OrderedRecord { fields } => {
            let (first, rest) = path.split_first().ok_or_else(refused)?;
            let value = fields
                .iter()
                .find(|(name, _)| name == first)
                .map(|(_, v)| v)
                .ok_or_else(refused)?;
            trace(core, value, rest, env, depth + 1)
        }
        CoreExpr::Local { reference }
            if env.call.is_none() && reference.id == CORE_APPLICATION_INPUT_LOCAL_ID =>
        {
            Ok(path.to_vec())
        }
        CoreExpr::Local { reference } => {
            if let Some(value) = env.lets.get(reference.id.as_str()) {
                return trace(core, value, path, env, depth + 1);
            }
            let (params, args, caller) = env.call.ok_or_else(refused)?;
            let index = params
                .iter()
                .position(|p| p == reference)
                .ok_or_else(refused)?;
            trace(
                core,
                args.get(index).ok_or_else(refused)?,
                path,
                caller,
                depth + 1,
            )
        }
        CoreExpr::Field { base, field } => {
            let mut longer = vec![field.clone()];
            longer.extend_from_slice(path);
            trace(core, base, &longer, env, depth + 1)
        }
        CoreExpr::Call { callee, args, .. } => {
            let function = callee
                .strip_prefix(core.coordinate.as_str())
                .and_then(|name| name.strip_prefix('.'))
                .and_then(|name| core.functions.get(name))
                .ok_or_else(refused)?;
            if function.params.len() != args.len() {
                return Err(refused());
            }
            let inner = Env {
                lets: function
                    .body
                    .bindings
                    .iter()
                    .map(|b| (b.binding.id.as_str(), &b.value))
                    .collect(),
                call: Some((&function.params, args, env)),
            };
            trace(core, &function.body.result, path, &inner, depth + 1)
        }
        _ => Err(refused()),
    }
}

fn declare_pure_block<'a>(block: &'a CorePureBlock, scope: &mut Scope<'a>) {
    for binding in &block.bindings {
        scope.insert(&binding.binding.id, &binding.binding);
        declare_expr(&binding.value, scope, 0);
    }
    declare_expr(&block.result, scope, 0);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn int(width: &str, value: &str) -> CoreExpr {
        CoreExpr::Const(CoreValue::Int {
            width: width.to_owned(),
            value: value.to_owned(),
        })
    }

    fn priced(expr: &CoreExpr) -> Result<(u64, Shape)> {
        let core = CoreModule {
            api_version: String::new(),
            coordinate: "test@1".to_owned(),
            imports: Vec::new(),
            types: BTreeMap::new(),
            functions: BTreeMap::new(),
            intents: BTreeMap::new(),
            required_core_capabilities: Vec::new(),
        };
        let cache = RefCell::new(BTreeMap::new());
        let effects = BTreeMap::new();
        let meter = Meter {
            core: &core,
            pure_functions: &[],
            effects: &effects,
            scope: Scope::new(),
            cache: &cache,
            visiting: Vec::new(),
        };
        meter.expr(expr, 0)
    }

    fn at(list: CoreExpr) -> CoreExpr {
        CoreExpr::Call {
            callee: "core.list.at".to_owned(),
            type_args: Vec::new(),
            args: vec![list, int("u64", "0")],
        }
    }

    /// `core.list.at([{x: 1u8}], 0u64).x` (flyingrobots/amblicit#446, raised on flyingrobots/echo#1300).
    ///
    /// - `{x: 1u8}`: the constant 5 + 1 = 6 and the record 5 + 1 = 6: 12. The list: 12 + (5 + 1) = 18.
    /// - `core.list.at(.., 0u64)`: the index 5 + 8 = 13 and the read 5 + (8 + 1) = 14: 18 + 13 + 14 = 45.
    /// - `.x`: 5 + (1 + 1) = 7: 52.
    #[test]
    fn a_field_of_a_listed_record_is_priced() {
        let record = CoreExpr::Record {
            fields: [("x".to_owned(), int("u8", "1"))].into_iter().collect(),
        };
        let expr = CoreExpr::Field {
            base: Box::new(at(CoreExpr::List {
                values: vec![record],
            })),
            field: "x".to_owned(),
        };
        assert_eq!(priced(&expr), Ok((52, Shape::Leaf(1))));
    }

    /// `core.list.at([[1u8, 2u8]], 0u64)` keeps the inner list: `core.list.at` of it prices.
    ///
    /// - `[1u8, 2u8]`: 6 + 6 + (5 + 2) = 19. The outer list: 19 + (5 + 2) = 26.
    /// - The outer read: 13 + 5 + (8 + 2) = 28: 54. The inner read: 13 + 5 + (8 + 1) = 27: 81.
    #[test]
    fn an_item_of_a_listed_list_is_priced() {
        let inner = CoreExpr::List {
            values: vec![int("u8", "1"), int("u8", "2")],
        };
        let expr = at(at(CoreExpr::List {
            values: vec![inner],
        }));
        assert_eq!(priced(&expr), Ok((81, Shape::Leaf(1))));
    }

    /// The empty list literal still has no item bytes.
    #[test]
    fn an_empty_list_literal_has_no_item_bytes() {
        assert_eq!(
            priced(&CoreExpr::List { values: Vec::new() }),
            Ok((
                5,
                Shape::List {
                    max: 0,
                    item: Box::new(Shape::Leaf(0))
                }
            ))
        );
    }
}

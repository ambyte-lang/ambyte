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
//! Both fields are emitted only for an intent whose every effect has adapter key templates; an intent with
//! no effect, or none with templates, carries neither. Constructs this calculation does not price (a
//! source helper call, a fold, a match, a variant, an attempt, an external action, input constraints) are
//! refused rather than priced as zero.

use std::collections::BTreeMap;

use super::{CoreModule, CoreType};
use crate::canonical::{encode_canonical_cbor, CanonicalValue};
use crate::core_ir::{
    resolved_core_type, CoreBlock, CoreBound, CoreExpr, CoreIntent, CoreNode, CorePredicate,
    CoreValue, LocalRef, CORE_APPLICATION_INPUT_LOCAL_ID,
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
    Leaf(u64),
    Record(BTreeMap<String, Shape>),
    List { max: u64, item: Box<Shape> },
}

impl Shape {
    fn bytes(&self) -> Result<u64> {
        match self {
            Shape::Leaf(n) => Ok(*n),
            Shape::Record(fields) => fields.values().try_fold(0, |acc, f| add(acc, f.bytes()?)),
            Shape::List { max, item } => max
                .checked_mul(item.bytes()?)
                .ok_or(EffectBoundError::Overflow),
        }
    }

    fn join(&self, other: &Shape) -> Result<Shape> {
        Ok(match (self, other) {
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
    let meter = Meter { core, effects };
    let units = meter.block(&intent.body, 0)?;
    let declaration = declaration(intent, effects)?;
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

struct Meter<'a> {
    core: &'a CoreModule,
    effects: &'a BTreeMap<String, EffectKeyFact>,
}

impl Meter<'_> {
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
            CoreNode::Require { predicate, .. } => {
                add(self.predicate(predicate, depth)?, event(1)?)?
            }
            CoreNode::Effect {
                binding,
                effect,
                input,
                ..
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
                add(charge, event(touched)?)?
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
            CoreNode::Attempt { .. } => {
                return Err(EffectBoundError::Unsupported("attempt".into()))
            }
            CoreNode::ExternalActionRequest { .. } => {
                return Err(EffectBoundError::Unsupported("external action".into()))
            }
        })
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
                let mut charge = 0;
                let mut item = Shape::Leaf(0);
                for value in values {
                    let (c, s) = self.expr(value, depth + 1)?;
                    charge = add(charge, c)?;
                    item = item.join(&s)?;
                }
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
            CoreExpr::Call { callee, .. } => {
                return Err(EffectBoundError::Unsupported(format!("call {callee}")))
            }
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
            CoreExpr::Fail { .. } => (event(0)?, Shape::Leaf(0)),
            CoreExpr::Variant { .. } => return unsupported("variant"),
            CoreExpr::Fold { .. } => return unsupported("fold"),
            CoreExpr::Match { .. } => return unsupported("match"),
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
fn declaration(intent: &CoreIntent, effects: &BTreeMap<String, EffectKeyFact>) -> Result<Vec<u8>> {
    let mut lets = BTreeMap::new();
    let mut templates: Vec<EffectKeyTemplate> = Vec::new();
    walk_keys(&intent.body, effects, &mut lets, &mut templates)?;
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
                    let rewritten = rewrite(template, input, lets)?;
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
                walk_keys(then_block, effects, &mut lets.clone(), out)?;
                walk_keys(else_block, effects, &mut lets.clone(), out)?;
            }
            CoreNode::For { body, .. } => walk_keys(body, effects, &mut lets.clone(), out)?,
            _ => {}
        }
    }
    Ok(())
}

fn rewrite(
    template: &EffectKeyTemplate,
    input: &CoreExpr,
    lets: &BTreeMap<&str, &CoreExpr>,
) -> Result<EffectKeyTemplate> {
    let component = |c: &EffectKeyComponent| -> Result<EffectKeyComponent> {
        match c {
            EffectKeyComponent::Constant(_) => Ok(c.clone()),
            EffectKeyComponent::Input(path) => {
                trace(input, path, lets, 0).map(EffectKeyComponent::Input)
            }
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

/// The invocation-input path that `path` into the value of `expr` reaches.
fn trace(
    expr: &CoreExpr,
    path: &[String],
    lets: &BTreeMap<&str, &CoreExpr>,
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
                fields.get(first).ok_or_else(refused)?,
                rest,
                lets,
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
            trace(value, rest, lets, depth + 1)
        }
        CoreExpr::Local { reference } if reference.id == CORE_APPLICATION_INPUT_LOCAL_ID => {
            Ok(path.to_vec())
        }
        CoreExpr::Local { reference } => {
            let value = lets.get(reference.id.as_str()).ok_or_else(refused)?;
            trace(value, path, lets, depth + 1)
        }
        CoreExpr::Field { base, field } => {
            let mut longer = vec![field.clone()];
            longer.extend_from_slice(path);
            trace(base, &longer, lets, depth + 1)
        }
        _ => Err(refused()),
    }
}

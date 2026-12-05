//! Source checks for `ambyte.collections/v1` slot operations (ambyte-lang/ambyte#499).
//!
//! Slot operations are ordinary lawpack effects (ruling R1: no Core node kinds of their
//! own). The collections lawpack `ambyte.collections@1` exports `get`, `add`, `replace`,
//! `remove` and `commit`; this pass recognizes them by their authenticated signature and
//! checks, on the lowered Core, the laws the type system cannot state:
//!
//! - a mutation carries the reading of its own place taken by a `get` in the same
//!   operation (`ForeignSlotReading` otherwise), so a reading from another basis, or of
//!   another place, never stands for current observation;
//! - two mutations whose places resolve to one canonical place are refused
//!   (`SlotPlaceAlias`); places that only differ at run time are left to candidate
//!   normalization, whose `duplicateMutation` failure belongs to `commit`;
//! - an operation that mutates closes with exactly one top-level `commit` after every
//!   mutation, mapping the operation-level failures `capacity`, `duplicateMutation` and
//!   `ownerSurvival` (contract decision 3); otherwise `UndeclaredOperationFailures`.
//!
//! Payloads, owners and descriptions are kept apart by the lawpack's types: `Owner`,
//! `Seen` and `Description` are nominal, so a payload or a copied description in their
//! place is a `TypeMismatch` before this pass runs.

use std::collections::{BTreeMap, BTreeSet};

use crate::core_ir::{CoreBlock, CoreExpr, CoreModule, CoreNode};
use crate::token::Span;

use super::{error, CompilerContext, CompilerError, CompilerErrorKind, CompilerStage};

/// The semantic lawpack whose effects this pass checks.
const COLLECTIONS_LAWPACK: &str = "ambyte.collections@1";
/// The failures every mutating operation declares on its `commit`.
const OPERATION_FAILURES: [&str; 3] = ["capacity", "duplicateMutation", "ownerSurvival"];
/// Let chains in lowered Core are acyclic; this only bounds a hostile input.
const MAX_RESOLUTION_DEPTH: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Get,
    Mutation,
    Commit,
}

struct Mutation<'a> {
    effect: &'a str,
    input: &'a CoreExpr,
    top_level: usize,
}

#[derive(Default)]
struct Facts<'a> {
    lets: BTreeMap<&'a str, &'a CoreExpr>,
    gets: BTreeMap<&'a str, &'a CoreExpr>,
    mutations: Vec<Mutation<'a>>,
    /// Top-level index, whether at top level, and mapped failures of each `commit`.
    commits: Vec<(usize, bool, BTreeSet<&'a str>)>,
}

fn role(context: &CompilerContext, effect: &str) -> Option<Role> {
    let signature = context.effect_signatures.get(effect)?;
    if signature.lawpack.coordinate != COLLECTIONS_LAWPACK {
        return None;
    }
    match signature
        .coordinate
        .strip_prefix(COLLECTIONS_LAWPACK)?
        .strip_prefix('.')?
    {
        "get" => Some(Role::Get),
        "add" | "replace" | "remove" => Some(Role::Mutation),
        "commit" => Some(Role::Commit),
        _ => None,
    }
}

fn collect<'a>(
    context: &CompilerContext,
    block: &'a CoreBlock,
    top_level: Option<usize>,
    facts: &mut Facts<'a>,
) {
    for (index, node) in block.nodes.iter().enumerate() {
        let position = top_level.unwrap_or(index);
        match node {
            CoreNode::Let { binding, value } => {
                facts.lets.insert(binding.id.as_str(), value);
            }
            CoreNode::Effect {
                binding,
                effect,
                input,
                obstruction_map,
            } => match role(context, effect) {
                Some(Role::Get) => {
                    facts.gets.insert(binding.id.as_str(), input);
                }
                Some(Role::Mutation) => facts.mutations.push(Mutation {
                    effect,
                    input,
                    top_level: position,
                }),
                Some(Role::Commit) => facts.commits.push((
                    position,
                    top_level.is_none(),
                    obstruction_map.keys().map(String::as_str).collect(),
                )),
                None => {}
            },
            CoreNode::For { body, .. } => collect(context, body, Some(position), facts),
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } => {
                collect(context, then_block, Some(position), facts);
                collect(context, else_block, Some(position), facts);
            }
            CoreNode::Require { .. }
            | CoreNode::Attempt { .. }
            | CoreNode::ExternalActionRequest { .. } => {}
        }
    }
}

/// `expr` with every `let`-bound local replaced by its value, so two spellings of one
/// place compare equal. Effect results and parameters stay locals.
fn resolve(expr: &CoreExpr, lets: &BTreeMap<&str, &CoreExpr>, depth: usize) -> CoreExpr {
    if depth > MAX_RESOLUTION_DEPTH {
        return expr.clone();
    }
    match expr {
        CoreExpr::Local { reference } => lets
            .get(reference.id.as_str())
            .map_or_else(|| expr.clone(), |value| resolve(value, lets, depth + 1)),
        CoreExpr::Record { fields } => CoreExpr::Record {
            fields: fields
                .iter()
                .map(|(name, value)| (name.clone(), resolve(value, lets, depth + 1)))
                .collect(),
        },
        CoreExpr::OrderedRecord { fields } => CoreExpr::Record {
            fields: fields
                .iter()
                .map(|(name, value)| (name.clone(), resolve(value, lets, depth + 1)))
                .collect(),
        },
        CoreExpr::Field { base, field } => {
            let base = resolve(base, lets, depth + 1);
            match base {
                CoreExpr::Record { mut fields } if fields.contains_key(field) => {
                    fields.remove(field).unwrap_or(CoreExpr::Record { fields })
                }
                base => CoreExpr::Field {
                    base: Box::new(base),
                    field: field.clone(),
                },
            }
        }
        _ => expr.clone(),
    }
}

fn field_of(expr: &CoreExpr, name: &str) -> CoreExpr {
    match expr {
        CoreExpr::Record { fields } if fields.contains_key(name) => fields[name].clone(),
        _ => CoreExpr::Field {
            base: Box::new(expr.clone()),
            field: name.to_owned(),
        },
    }
}

fn refusal(kind: CompilerErrorKind, message: String) -> CompilerError {
    error(CompilerStage::LowerCore, kind, message, Span::new(0, 0))
}

fn check_intent(
    context: &CompilerContext,
    name: &str,
    body: &CoreBlock,
    errors: &mut Vec<CompilerError>,
) {
    let mut facts = Facts::default();
    collect(context, body, None, &mut facts);
    let mut places: Vec<(CoreExpr, &str)> = Vec::new();
    for mutation in &facts.mutations {
        let input = resolve(mutation.input, &facts.lets, 0);
        let place = field_of(&input, "place");
        let witnessed = match field_of(&input, "seen") {
            CoreExpr::Field { base, field } if field == "seen" => match *base {
                CoreExpr::Local { reference } => facts
                    .gets
                    .get(reference.id.as_str())
                    .is_some_and(|read| resolve(read, &facts.lets, 0) == place),
                _ => false,
            },
            _ => false,
        };
        if !witnessed {
            errors.push(refusal(
                CompilerErrorKind::ForeignSlotReading,
                format!(
                    "intent `{name}`: `{}` is not witnessed by a `get` of its own place in this operation",
                    mutation.effect
                ),
            ));
        }
        if let Some((_, earlier)) = places.iter().find(|(seen, _)| *seen == place) {
            errors.push(refusal(
                CompilerErrorKind::SlotPlaceAlias,
                format!(
                    "intent `{name}`: `{}` and `{earlier}` mutate one canonical place",
                    mutation.effect
                ),
            ));
        } else {
            places.push((place, mutation.effect));
        }
    }
    let Some(last) = facts
        .mutations
        .iter()
        .map(|mutation| mutation.top_level)
        .max()
    else {
        return;
    };
    let declared = match facts.commits.as_slice() {
        [(position, true, failures)] => {
            *position > last && failures.iter().copied().eq(OPERATION_FAILURES)
        }
        _ => false,
    };
    if !declared {
        errors.push(refusal(
            CompilerErrorKind::UndeclaredOperationFailures,
            format!(
                "intent `{name}` mutates slots but does not close with one top-level `commit` mapping {}",
                OPERATION_FAILURES.join(", ")
            ),
        ));
    }
}

/// Refuse slot operations that break the collections source laws.
pub(super) fn check_collections_slots(
    context: &CompilerContext,
    core: &CoreModule,
) -> Result<(), Vec<CompilerError>> {
    let mut errors = Vec::new();
    for (name, intent) in &core.intents {
        check_intent(context, name, &intent.body, &mut errors);
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

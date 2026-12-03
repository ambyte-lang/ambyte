//! The operational requirement `R` of a straight-line typed-read program and
//! the ceilings a lawpack must declare for it to be admitted.
//!
//! Echo admits a bounded read only when `R` fits the package's declared
//! ceilings (flyingrobots/echo#1080, Table 31g), and refuses it otherwise;
//! the remedy is to emit the program with sufficient ceilings
//! (flyingrobots/amblicit#359). `R` is derived here from the program itself
//! by the evaluator's own charging rule, never from a fitted number:
//!
//! - validation takes one step per value node of the input record;
//! - copying the input takes one step and one 64-byte cell per node, keys
//!   included, plus the byte length of each key and of each bytes value;
//! - `Field(Local input, f)` takes two steps and copies the whole input once;
//! - the input copies are the input charge, the basis, and per read its input
//!   expression and the guard's right operand: `2 + 2N` in all;
//! - per read: `C + 4` steps (instruction, input expression, validation) and
//!   `64 + M` bytes of delivery; per guard `C + 6` steps and `64 + M` bytes
//!   for the local copy; the result's local copy, validation and output
//!   charge add 4 steps and `2 (64 + M)` bytes; the basis adds 3 steps.
//!
//! For the retained one-read program this is Table 31g: 67 steps and
//! `3,588 + 4M + 4E` bytes.

use amblicit_syntax::{CompareOp, CoreExpr, CoreModule, CoreNode, CorePredicate, CoreType};
use std::collections::BTreeMap;

/// A cell of the charged value store (`VALUE_CELL_BYTES`).
const CELL: u64 = 64;

/// The ceilings of an operation that its program needs, one per ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Requirement {
    pub steps: u64,
    pub allocated_bytes: u64,
    pub output_bytes: u64,
    pub reads: u64,
    pub read_bytes: u64,
}

/// The cost-relevant structure of a value type.
#[derive(Default)]
struct Shape {
    /// Value nodes (validation steps; one charged node each).
    values: u64,
    /// Record keys (one charged node each).
    keys: u64,
    /// Length of every key's text.
    key_bytes: u64,
    /// Bytes of fixed-length values.
    fixed_bytes: u64,
    /// Maximum bytes of bounded-length values.
    variable_bytes: u64,
}

fn bytes_reference(reference: &str) -> Option<(u64, u64)> {
    let inner = reference.strip_prefix("Bytes<")?.strip_suffix('>')?;
    if let Some(exact) = inner.strip_prefix("exact=") {
        let exact = exact.parse().ok()?;
        return Some((exact, exact));
    }
    inner.strip_prefix("max=")?.parse().ok().map(|max| (0, max))
}

fn bytes_of(types: &BTreeMap<String, CoreType>, reference: &str) -> Option<(u64, u64)> {
    match types.get(reference) {
        Some(CoreType::Bytes { min, max }) => Some((min.unwrap_or(0), *max)),
        Some(_) => None,
        None => bytes_reference(reference),
    }
}

fn shape(types: &BTreeMap<String, CoreType>, reference: &str, into: &mut Shape) -> Option<()> {
    into.values += 1;
    if let Some((min, max)) = bytes_of(types, reference) {
        if min == max {
            into.fixed_bytes += max;
        } else {
            into.variable_bytes += max;
        }
        return Some(());
    }
    let Some(CoreType::Record { fields }) = types.get(reference) else {
        return None;
    };
    for (name, ty) in fields {
        into.keys += 1;
        into.key_bytes += u64::try_from(name.len()).ok()?;
        shape(types, ty, into)?;
    }
    Some(())
}

fn field_of_input_name(node: &CoreNode) -> Option<&str> {
    match node {
        CoreNode::Effect {
            input: CoreExpr::Field { field, .. },
            ..
        } => Some(field.as_str()),
        _ => None,
    }
}

fn field_of_input<'a>(expr: &'a CoreExpr, is_input: &dyn Fn(&CoreExpr) -> bool) -> Option<&'a str> {
    match expr {
        CoreExpr::Field { base, field } if is_input(base) => Some(field.as_str()),
        _ => None,
    }
}

/// `R` of the intent `name`, or `None` when the intent is not a straight-line
/// sequence of node-atom reads, each compared with one input field.
pub(crate) fn requirement(core: &CoreModule, name: &str) -> Option<Requirement> {
    let intent = core.intents.get(name)?;
    let input_id = "arg.0";
    // A type of this Core is keyed by its short name and referenced by its
    // coordinate-qualified one.
    let qualified: BTreeMap<String, CoreType> = core
        .types
        .iter()
        .flat_map(|(key, ty)| {
            [
                (key.clone(), ty.clone()),
                (format!("{}.{key}", core.coordinate), ty.clone()),
            ]
        })
        .collect();
    let types = &qualified;
    let mut input = Shape::default();
    shape(types, &intent.input, &mut input)?;
    let Some(CoreType::Record { fields }) = types.get(&intent.input) else {
        return None;
    };
    let local_input =
        |expr: &CoreExpr| matches!(expr, CoreExpr::Local { reference } if reference.id == input_id);
    // The rule counts a basis of three expression steps and no input
    // constraint; any other program has a different requirement.
    if !intent.input_constraints.is_empty() {
        return None;
    }
    let nodes = &intent.body.nodes;
    if nodes.is_empty() || nodes.len() % 2 != 0 {
        return None;
    }
    let mut reads: Vec<(u64, String)> = Vec::new();
    let mut used: Vec<&str> = Vec::new();
    for (first, second) in nodes.iter().zip(nodes.iter().skip(1)).step_by(2) {
        let (CoreNode::Effect { binding, input, .. }, CoreNode::Require { predicate, .. }) =
            (first, second)
        else {
            return None;
        };
        let CorePredicate::Compare {
            op: CompareOp::Eq,
            left,
            right,
        } = predicate
        else {
            return None;
        };
        let address = field_of_input(input, &local_input)?;
        let expected = field_of_input(right, &local_input)?;
        if !matches!(left, CoreExpr::Local { reference } if reference.id == binding.id)
            || used.contains(&address)
            || used.contains(&expected)
        {
            return None;
        }
        used.extend([address, expected]);
        let (_, max) = bytes_of(types, &binding.ty)?;
        reads.push((max, binding.id.clone()));
    }
    // Every input field is one read's address or its expected bytes.
    if used.len() != fields.len() {
        return None;
    }
    let first_address = field_of_input_name(nodes.first()?)?;
    let is_basis = matches!(
        &intent.basis,
        Some(CoreExpr::Field { base, field })
            if field == "nodeId"
                && matches!(&**base, CoreExpr::Field { base, field }
                    if field == first_address && local_input(base))
    );
    if !is_basis {
        return None;
    }
    let CoreExpr::Local { reference } = &intent.body.result else {
        return None;
    };
    let result = reads.iter().find(|(_, id)| *id == reference.id)?.0;
    arithmetic(&input, &reads, result)
}

/// The sums of the module's rule, for the shape of the input and the reads
/// `(M, binding)` in order, the last read's `M` being `result`.
fn arithmetic(input: &Shape, reads: &[(u64, String)], result: u64) -> Option<Requirement> {
    let n = u64::try_from(reads.len()).ok()?;
    let copy_steps = input.values + input.keys;
    let copy_bytes = CELL
        .checked_mul(copy_steps)?
        .checked_add(input.key_bytes)?
        .checked_add(input.fixed_bytes)?
        .checked_add(input.variable_bytes)?;
    let steps = input
        .values
        .checked_add(copy_steps)?
        .checked_add(3 + copy_steps)?
        .checked_add(n.checked_mul(2 * copy_steps + 10)?)?
        .checked_add(4)?;
    let delivery = reads
        .iter()
        .try_fold(0_u64, |sum, (max, _)| sum.checked_add(2 * (CELL + max)))?;
    let allocated_bytes = (2 + 2 * n)
        .checked_mul(copy_bytes)?
        .checked_add(delivery)?
        .checked_add(2 * (CELL + result))?;
    let head = match result {
        0..=23 => 1,
        24..=0xff => 2,
        0x100..=0xffff => 3,
        0x1_0000..=0xffff_ffff => 5,
        _ => 9,
    };
    Some(Requirement {
        steps,
        allocated_bytes,
        output_bytes: head + result,
        reads: n,
        read_bytes: reads
            .iter()
            .try_fold(0_u64, |sum, (max, _)| sum.checked_add(*max))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bounded_read_golden::{one_read_core, two_reads_core};

    /// The retained one-read program: Table 31g, `67` steps and
    /// `3,588 + 4M + 4E` bytes, from the rule and not from the table.
    #[test]
    fn the_rule_reproduces_the_one_read_requirement() {
        let m = 1_048_576;
        assert_eq!(
            requirement(&one_read_core().expect("core"), "replaceRange"),
            Some(Requirement {
                steps: 67,
                allocated_bytes: 3_588 + 4 * m + 4 * m,
                output_bytes: 5 + m,
                reads: 1,
                read_bytes: m,
            })
        );
    }

    /// The two-read program: 164 steps, six input copies of
    /// `1,610 + E1 + E2` bytes (21 nodes of 64, 38 key bytes, two addresses of
    /// 114 fixed bytes) and three pairs of cells and `M`.
    #[test]
    fn the_two_read_requirement_follows_the_rule() {
        let m = 1_048_576;
        assert_eq!(
            requirement(&two_reads_core().expect("core"), "replaceRange"),
            Some(Requirement {
                steps: 164,
                allocated_bytes: 6 * (1_610 + 2 * m) + 3 * 2 * (64 + m),
                output_bytes: 5 + m,
                reads: 2,
                read_bytes: 2 * m,
            })
        );
        assert_eq!(18_884_412, 6 * (1_610 + 2 * m) + 3 * 2 * (64 + m));
    }
}

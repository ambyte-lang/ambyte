//! This module owns reachable value sizes for the shared-read meter (#335,
//! level 2).
//!
//! Level 1 proves upper bounds on list lengths (`reachable`). Charges that scale
//! with a whole value's size, the comparison scan and the copies a foreign call
//! makes, were still sized at the declared type maximum. Here the same bounds
//! size those values: a list proven to hold at most `n` items is charged for
//! `n` items, never more than its declared maximum, and a record is sized field
//! by field. A value without a proven bound keeps its declared size. The result
//! is the componentwise minimum of this sizing and the declared one, and both
//! are upper bounds on the concrete value, so the minimum is as well.
use super::reachable::Reach;
use super::{
    expression_type_coordinate, resolved_core_type, CoreExpr, CoreType, Meter, Scope, Value,
    MAX_CORE_GRAPH_DEPTH, MAX_CORE_TYPE_DEPTH,
};

impl<'a> Meter<'a> {
    /// An upper bound on the size of the value `expr` evaluates to, sized by
    /// proven list lengths where the meter has them.
    pub(super) fn sized_value(
        &mut self,
        expr: &'a CoreExpr,
        available: &Scope<'a>,
        depth: usize,
    ) -> Option<Value> {
        if depth > MAX_CORE_GRAPH_DEPTH {
            return None;
        }
        let declared = self.value(expr, available, depth)?;
        if !self.shared {
            return Some(declared);
        }
        let sized = match expr {
            CoreExpr::Record { fields } => {
                let mut total = Value::CELL;
                for (key, child) in fields {
                    let child = self.sized_value(child, available, depth + 1)?;
                    total = total.add(Self::field(key, child)?)?;
                }
                Some(total)
            }
            CoreExpr::OrderedRecord { fields } => {
                let mut total = Value::CELL;
                for (key, child) in fields {
                    let child = self.sized_value(child, available, depth + 1)?;
                    total = total.add(Self::field(key, child)?)?;
                }
                Some(total)
            }
            CoreExpr::Local { .. } | CoreExpr::Field { .. } | CoreExpr::Call { .. } => {
                Some(self.reach_sized(expr, available, depth, declared)?)
            }
            _ => None,
        };
        Some(match sized {
            Some(sized) => Value {
                cells: declared.cells.min(sized.cells),
                bytes: declared.bytes.min(sized.bytes),
            },
            None => declared,
        })
    }

    /// The sized value of a named value, or `declared` when its type has no
    /// coordinate.
    fn reach_sized(
        &mut self,
        expr: &'a CoreExpr,
        available: &Scope<'a>,
        depth: usize,
        declared: Value,
    ) -> Option<Value> {
        let reach = self.reach(expr, available, depth + 1)?;
        match expression_type_coordinate(self.core, self.facts, expr, available) {
            Some(coordinate) => self.sized_type(&coordinate, &reach, 0),
            None => Some(declared),
        }
    }

    /// The size of a value of type `name` whose lists are bounded by `reach`.
    ///
    /// The result depends on `reach`, so it is never kept by type. Where no
    /// bound applies it is the declared size, which is: the walk therefore
    /// follows only the paths that carry a bound.
    pub(super) fn sized_type(&self, name: &str, reach: &Reach, depth: usize) -> Option<Value> {
        if reach.is_empty() {
            return self.value_type(name, depth);
        }
        if depth > MAX_CORE_TYPE_DEPTH {
            return None;
        }
        #[cfg(test)]
        super::shared_types::computation();
        match resolved_core_type(self.core, name)? {
            CoreType::List { item, max } => {
                #[cfg(test)]
                super::shared_types::edge();
                let bound = reach.get(&Vec::new()).copied().map_or(max, |n| n.min(max));
                let item = self.value_type(&item, depth + 1)?;
                Value::CELL.add(Value {
                    cells: item.cells.checked_mul(bound)?,
                    bytes: item.bytes.checked_mul(bound)?,
                })
            }
            CoreType::Record { fields } => {
                fields.iter().try_fold(Value::CELL, |total, (key, ty)| {
                    #[cfg(test)]
                    super::shared_types::edge();
                    let child = self.sized_type(ty, &under_field(reach, key), depth + 1)?;
                    total.add(Self::field(key, child)?)
                })
            }
            CoreType::Nominal { representation, .. } => {
                #[cfg(test)]
                super::shared_types::edge();
                self.sized_type(&representation, reach, depth + 1)
            }
            _ => self.value_type(name, depth),
        }
    }
}

/// The bounds that apply inside field `key`.
fn under_field(reach: &Reach, key: &str) -> Reach {
    reach
        .iter()
        .filter_map(|(path, bound)| match path.split_first() {
            Some((head, rest)) if head == key => Some((rest.to_vec(), *bound)),
            _ => None,
        })
        .collect()
}

//! This module owns the static bound under `ambyte-tariff/3`: every event at `a + b*t`, with `t` the most
//! logical bytes it can touch (Tables 1 and 2 of `docs/design/ambyte-tariff-3-decision.md`).
//!
//! Each binding's static [`Shape`] comes from the step that binds it, or for a parameter from the caller.
//! A record keeps its fields and a list its item, so a projection or an index is bounded by the part it
//! delivers. A name with no shape (a parameter the caller did not size, text read from a slot) is refused
//! (`Unsized`) rather than priced as zero.

use std::collections::BTreeMap;

use super::{Bound, BoundError};
use crate::ir::{IntTy, Op, Region, Shape, Ty};
use crate::tariff::{int_size, ReadCoefficients};

/// The static shape of each binding in scope.
pub(super) type Sizes = BTreeMap<String, Shape>;

fn add(a: u64, b: u64) -> Result<u64, BoundError> {
    a.checked_add(b).ok_or(BoundError::Overflow)
}

fn bytes(shape: &Shape) -> Result<u64, BoundError> {
    shape.bytes().ok_or(BoundError::Overflow)
}

fn shape_of(sizes: &Sizes, name: &str) -> Result<Shape, BoundError> {
    sizes
        .get(name)
        .cloned()
        .ok_or_else(|| BoundError::Unsized(name.to_owned()))
}

fn ty_size(ty: Ty) -> Option<u64> {
    match ty {
        Ty::Int(i) => Some(int_size(i)),
        Ty::Bool => Some(1),
        Ty::Str | Ty::Bytes | Ty::Record => None,
    }
}

/// The bound of a region, and its result's shape (an empty leaf without one).
pub(super) fn region(
    region: &Region,
    outer: &Sizes,
    price: ReadCoefficients,
) -> Result<(Bound, Shape), BoundError> {
    let mut sizes = outer.clone();
    let mut total = Bound {
        charge: 0,
        failures: 0,
    };
    for step in &region.steps {
        let (b, shape) = event(&step.op, &sizes, price)?;
        total.charge = add(total.charge, b.charge)?;
        total.failures = add(total.failures, b.failures)?;
        if step.op.binds_name() {
            sizes.insert(step.name.clone(), shape);
        }
    }
    let result = match &region.result {
        Some(name) => shape_of(&sizes, name)?,
        None => Shape::Leaf(0),
    };
    Ok((total, result))
}

fn priced(price: ReadCoefficients, t: u64, failures: u64) -> Result<Bound, BoundError> {
    Ok(Bound {
        charge: price.price(t).map_err(|_| BoundError::Overflow)?,
        failures,
    })
}

/// One step's bound and its result's shape.
#[allow(
    clippy::too_many_lines,
    reason = "one arm per operation of the plan language"
)]
fn event(op: &Op, sizes: &Sizes, price: ReadCoefficients) -> Result<(Bound, Shape), BoundError> {
    let shape = |n: &str| shape_of(sizes, n);
    let size = |n: &str| bytes(&shape(n)?);
    let leaf = Shape::Leaf;
    Ok(match op {
        Op::Const(v) => {
            // Charged its logical bytes; the shape (which may be larger, item count times the largest
            // item) bounds only what later events touch.
            (
                priced(price, crate::tariff::logical_size(v), 0)?,
                Shape::of(v),
            )
        }
        Op::Arith(_, ty, a, b) => {
            let w = int_size(*ty);
            let t = add(add(size(a)?, size(b)?)?, w)?;
            (priced(price, t, 1)?, leaf(w))
        }
        // A comparison can fail with `operand_type`; its result is a Bool.
        Op::Cmp(_, a, b) => (
            priced(price, add(add(size(a)?, size(b)?)?, 1)?, 1)?,
            leaf(1),
        ),
        Op::Fail(_) => (priced(price, 0, 1)?, leaf(0)),
        Op::Require(c) => (priced(price, size(c)?, 1)?, leaf(0)),
        Op::If(c, then, orelse) => {
            let select = priced(price, size(c)?, 0)?;
            let (t, ts) = region(then, sizes, price)?;
            let (e, es) = region(orelse, sizes, price)?;
            (
                Bound {
                    charge: add(select.charge, t.charge.max(e.charge))?,
                    failures: t.failures.max(e.failures),
                },
                ts.join(&es).ok_or(BoundError::Overflow)?,
            )
        }
        Op::Loop {
            rounds,
            index,
            body,
            fold,
        } => {
            let init = fold.as_ref().map(|f| shape(&f.init)).transpose()?;
            if *rounds == 0 {
                return Ok((
                    Bound {
                        charge: 0,
                        failures: 0,
                    },
                    // A collecting loop of no rounds is the empty list.
                    init.unwrap_or(Shape::List {
                        max: 0,
                        item: Box::new(leaf(0)),
                        cap: None,
                    }),
                ));
            }
            let body_bound = |init: &Option<Shape>| {
                let mut inner = sizes.clone();
                inner.insert(index.clone(), leaf(int_size(IntTy::U64)));
                if let (Some(f), Some(init)) = (fold, init) {
                    inner.insert(f.acc.clone(), init.clone());
                }
                let (b, result) = region(body, &inner, price)?;
                // The accumulator must not outgrow its initial shape for this bound to hold.
                let holds = init.as_ref().is_none_or(|init| init.covers(&result));
                Ok::<_, BoundError>((b, result, holds))
            };
            let (mut b, mut result, holds) = body_bound(&init)?;
            let mut init = init;
            if !holds {
                // A structured accumulator the body outgrows field- or item-wise keeps its byte bound.
                let widened = init.as_ref().and_then(Shape::bytes).map(leaf);
                let acc = || fold.as_ref().map_or_else(String::new, |f| f.acc.clone());
                let widened = widened.ok_or_else(|| BoundError::Unsized(acc()))?;
                let retry = body_bound(&Some(widened.clone()))?;
                if !retry.2 {
                    return Err(BoundError::Unsized(acc()));
                }
                (b, result) = (retry.0, retry.1);
                init = Some(widened);
            }
            let per_round = add(price.price(0).map_err(|_| BoundError::Overflow)?, b.charge)?;
            let n = u64::from(*rounds);
            let mul = |a: u64| a.checked_mul(n).ok_or(BoundError::Overflow);
            let out = match init {
                Some(init) => init,
                None => Shape::List {
                    max: n,
                    item: Box::new(result),
                    cap: None,
                },
            };
            (
                Bound {
                    charge: mul(per_round)?,
                    failures: mul(b.failures)?,
                },
                out,
            )
        }
        Op::Call(function, args) => {
            let mut inner = Sizes::new();
            for (param, arg) in function.params.iter().zip(args) {
                inner.insert(param.clone(), shape(arg)?);
            }
            let (b, result) = region(&function.body, &inner, price)?;
            (
                Bound {
                    charge: add(price.price(0).map_err(|_| BoundError::Overflow)?, b.charge)?,
                    failures: b.failures,
                },
                result,
            )
        }
        Op::Read(_, ty) => match ty_size(*ty) {
            Some(s) => (priced(price, s, 1)?, leaf(s)),
            None => return Err(BoundError::Unsized(format!("{ty:?} slot read"))),
        },
        Op::Has(_) => (priced(price, 1, 0)?, leaf(1)),
        Op::ReadAtom { max_bytes, .. } => (priced(price, *max_bytes, 1)?, leaf(*max_bytes)),
        Op::Write { value, .. } => (priced(price, size(value)?, 0)?, leaf(0)),
        Op::RecordLit(fields) => {
            let s = Shape::Record(
                fields
                    .iter()
                    .map(|(k, b)| Ok((k.clone(), shape(b)?)))
                    .collect::<Result<_, BoundError>>()?,
            );
            (priced(price, bytes(&s)?, 0)?, s)
        }
        Op::Project(r, field) => match shape(r)? {
            Shape::Record(fields) => {
                let f = fields
                    .get(field)
                    .cloned()
                    .ok_or_else(|| BoundError::Unsized(format!("{r}.{field}")))?;
                let whole = bytes(&Shape::Record(fields))?;
                (priced(price, add(whole, bytes(&f)?)?, 0)?, f)
            }
            _ => return Err(BoundError::Unsized(format!("{r}.{field}"))),
        },
        Op::ListLen(_) => (priced(price, 8, 0)?, leaf(8)),
        Op::ListAt(l, i) => match shape(l)? {
            Shape::List { item, .. } => {
                let t = add(size(i)?, bytes(&item)?)?;
                (priced(price, t, 1)?, *item)
            }
            _ => return Err(BoundError::Unsized(format!("{l}[{i}]"))),
        },
        Op::ScanEdges {
            max_items, item, ..
        } => {
            let s = Shape::List {
                max: *max_items,
                item: Box::new(item.clone()),
                cap: None,
            };
            (priced(price, bytes(&s)?, 1)?, s)
        }
    })
}

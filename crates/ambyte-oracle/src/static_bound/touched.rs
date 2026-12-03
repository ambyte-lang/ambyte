//! This module owns the static bound under `ambyte-tariff/3`: every event at `a + b*t`, with `t` the most
//! logical bytes it can touch (Tables 1 and 2 of `docs/design/ambyte-tariff-3-decision.md`).
//!
//! Each binding's maximum size comes from the step that binds it. A parameter, or text read from a slot,
//! has none, so an event that touches it is refused (`Unsized`) rather than priced as zero.

use std::collections::BTreeMap;

use super::{Bound, BoundError};
use crate::ir::{Op, Region, Ty};
use crate::tariff::{int_size, logical_size, ReadCoefficients};

/// The maximum logical size of each binding in scope.
pub(super) type Sizes = BTreeMap<String, u64>;

fn add(a: u64, b: u64) -> Result<u64, BoundError> {
    a.checked_add(b).ok_or(BoundError::Overflow)
}

fn size_of(sizes: &Sizes, name: &str) -> Result<u64, BoundError> {
    sizes
        .get(name)
        .copied()
        .ok_or_else(|| BoundError::Unsized(name.to_owned()))
}

fn ty_size(ty: Ty) -> Option<u64> {
    match ty {
        Ty::Int(i) => Some(int_size(i)),
        Ty::Bool => Some(1),
        Ty::Str | Ty::Bytes => None,
    }
}

/// The bound of a region, and the maximum size of its result (0 without one).
pub(super) fn region(
    region: &Region,
    outer: &Sizes,
    price: ReadCoefficients,
) -> Result<(Bound, u64), BoundError> {
    let mut sizes = outer.clone();
    let mut total = Bound {
        charge: 0,
        failures: 0,
    };
    for step in &region.steps {
        let (b, size) = event(&step.op, &sizes, price)?;
        total.charge = add(total.charge, b.charge)?;
        total.failures = add(total.failures, b.failures)?;
        if step.op.binds_name() {
            if let Some(size) = size {
                sizes.insert(step.name.clone(), size);
            } else {
                sizes.remove(&step.name);
            }
        }
    }
    let result = match &region.result {
        Some(name) => size_of(&sizes, name)?,
        None => 0,
    };
    Ok((total, result))
}

fn priced(price: ReadCoefficients, t: u64, failures: u64) -> Result<Bound, BoundError> {
    Ok(Bound {
        charge: price.price(t).map_err(|_| BoundError::Overflow)?,
        failures,
    })
}

/// One step's bound and its result's maximum size (`None` when it has none).
fn event(
    op: &Op,
    sizes: &Sizes,
    price: ReadCoefficients,
) -> Result<(Bound, Option<u64>), BoundError> {
    let size = |n: &str| size_of(sizes, n);
    Ok(match op {
        Op::Const(v) => (priced(price, logical_size(v), 0)?, Some(logical_size(v))),
        Op::Arith(_, ty, a, b) => {
            let w = int_size(*ty);
            let t = add(add(size(a)?, size(b)?)?, w)?;
            (priced(price, t, 1)?, Some(w))
        }
        // A comparison can fail with `operand_type`; its result is a Bool.
        Op::Cmp(_, a, b) => (priced(price, add(add(size(a)?, size(b)?)?, 1)?, 1)?, Some(1)),
        Op::Fail(_) => (priced(price, 0, 1)?, None),
        Op::Require(c) => (priced(price, size(c)?, 1)?, None),
        Op::If(c, then, orelse) => {
            let select = priced(price, size(c)?, 0)?;
            let (t, ts) = region(then, sizes, price)?;
            let (e, es) = region(orelse, sizes, price)?;
            (
                Bound {
                    charge: add(select.charge, t.charge.max(e.charge))?,
                    failures: t.failures.max(e.failures),
                },
                Some(ts.max(es)),
            )
        }
        Op::Loop {
            rounds,
            index,
            body,
            fold,
        } => {
            if *rounds == 0 {
                let init = fold.as_ref().map(|f| size(&f.init)).transpose()?;
                return Ok((
                    Bound {
                        charge: 0,
                        failures: 0,
                    },
                    Some(init.unwrap_or(0)),
                ));
            }
            let mut inner = sizes.clone();
            inner.insert(index.clone(), int_size(crate::ir::IntTy::U64));
            if let Some(f) = fold {
                inner.insert(f.acc.clone(), size(&f.init)?);
            }
            let (b, result) = region(body, &inner, price)?;
            if let Some(f) = fold {
                // The accumulator's size must not grow across rounds for this bound to hold.
                if result > size(&f.init)? {
                    return Err(BoundError::Unsized(f.acc.clone()));
                }
            }
            let per_round = add(price.price(0).map_err(|_| BoundError::Overflow)?, b.charge)?;
            let n = u64::from(*rounds);
            let mul = |a: u64| a.checked_mul(n).ok_or(BoundError::Overflow);
            let out = match fold {
                Some(f) => size(&f.init)?,
                None => mul(result)?,
            };
            (
                Bound {
                    charge: mul(per_round)?,
                    failures: mul(b.failures)?,
                },
                Some(out),
            )
        }
        Op::Call(function, args) => {
            let mut inner = Sizes::new();
            for (param, arg) in function.params.iter().zip(args) {
                inner.insert(param.clone(), size(arg)?);
            }
            let (b, result) = region(&function.body, &inner, price)?;
            (
                Bound {
                    charge: add(price.price(0).map_err(|_| BoundError::Overflow)?, b.charge)?,
                    failures: b.failures,
                },
                Some(result),
            )
        }
        Op::Read(_, ty) => match ty_size(*ty) {
            Some(s) => (priced(price, s, 1)?, Some(s)),
            None => return Err(BoundError::Unsized(format!("{ty:?} slot read"))),
        },
        Op::Has(_) => (priced(price, 1, 0)?, Some(1)),
        Op::ReadAtom { max_bytes, .. } => (priced(price, *max_bytes, 1)?, Some(*max_bytes)),
        Op::Write { value, .. } => (priced(price, size(value)?, 0)?, Some(0)),
    })
}

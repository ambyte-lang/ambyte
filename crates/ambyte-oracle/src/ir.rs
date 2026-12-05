//! This module owns the oracle's own small plan representation: steps, regions and their explicit edges.
//!
//! It is deliberately independent of the Amblicit compiler crates. Data edges are named inputs, control
//! edges come from `Require` (to every later step of its region), and effect edges are a write's `after`.

use std::rc::Rc;

use crate::atom::TypedAddress;

/// A source site: the line of a step. Sites order numerically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Site(pub u32);

/// A bounded integer type with checked arithmetic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntTy {
    /// Signed 8-bit.
    I8,
    /// Unsigned 64-bit.
    U64,
}

/// A scalar value type, as stored in a slot or held by a binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ty {
    /// An integer type.
    Int(IntTy),
    /// A boolean.
    Bool,
    /// A string.
    Str,
    /// A byte string (typed-atom profile only). It is not a slot type: `Bytes` values come from arguments
    /// and typed atom reads.
    Bytes,
    /// A record (effect profile only): the type of a graph write's value.
    Record,
}

/// A run-time value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    /// No value: the result of a region without a result binding.
    Unit,
    /// An `I8`.
    I8(i8),
    /// A `U64`.
    U64(u64),
    /// A boolean.
    Bool(bool),
    /// A string.
    Str(String),
    /// The collected round results of a non-folding loop.
    List(Vec<Value>),
    /// A byte string (typed-atom profile only). Equal when the bytes are equal.
    Bytes(Vec<u8>),
    /// A typed address (typed-atom profile only). It is not a scalar: it can only be the operand of a typed
    /// atom read, an argument or a result.
    Address(TypedAddress),
    /// A record of named fields (effect profile only).
    Record(std::collections::BTreeMap<String, Value>),
}

impl Value {
    /// The scalar type of this value, if it is a scalar.
    #[must_use]
    pub fn ty(&self) -> Option<Ty> {
        match self {
            Value::I8(_) => Some(Ty::Int(IntTy::I8)),
            Value::U64(_) => Some(Ty::Int(IntTy::U64)),
            Value::Bool(_) => Some(Ty::Bool),
            Value::Str(_) => Some(Ty::Str),
            Value::Bytes(_) => Some(Ty::Bytes),
            Value::Record(_) => Some(Ty::Record),
            Value::Unit | Value::List(_) | Value::Address(_) => None,
        }
    }
}

/// Checked arithmetic operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArithOp {
    /// Addition.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
}

/// Comparison operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CmpOp {
    /// Less than.
    Lt,
    /// Less than or equal.
    Le,
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
}

/// One part of a slot key: literal text, or the value of a binding (a data edge).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyPart {
    /// Literal text.
    Text(String),
    /// The rendered value of a named binding.
    Ref(String),
}

/// A fold's accumulator name and the binding it starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fold {
    /// The accumulator name visible in the body.
    pub acc: String,
    /// The binding the accumulator starts from.
    pub init: String,
}

/// The static maximum of a value (effect profile): its logical bytes, kept per field for a record and per
/// item for a list so that a projection or an index is bounded by the part it delivers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A value of at most this many logical bytes, with no known structure.
    Leaf(u64),
    /// A record with these fields.
    Record(std::collections::BTreeMap<String, Shape>),
    /// A list of at most `max` items of the item shape.
    List {
        /// The most items.
        max: u64,
        /// One item's shape.
        item: Box<Shape>,
        /// The most logical bytes of the whole list, when tighter than `max` items of the item shape: a
        /// list constant's own size, so a heterogeneous constant is never bounded above its bytes.
        cap: Option<u64>,
    },
}

impl Shape {
    /// The most logical bytes a value of this shape has; `None` on overflow.
    #[must_use]
    pub fn bytes(&self) -> Option<u64> {
        match self {
            Shape::Leaf(n) => Some(*n),
            Shape::Record(fields) => fields
                .values()
                .try_fold(0u64, |acc, f| acc.checked_add(f.bytes()?)),
            Shape::List { max, item, cap } => {
                let all = max.checked_mul(item.bytes()?);
                match (all, cap) {
                    (Some(all), Some(cap)) => Some(all.min(*cap)),
                    (None, Some(cap)) => Some(*cap),
                    (all, None) => all,
                }
            }
        }
    }

    /// The shape of a known value.
    #[must_use]
    pub fn of(value: &Value) -> Shape {
        match value {
            Value::Record(fields) => Shape::Record(
                fields
                    .iter()
                    .map(|(k, v)| (k.clone(), Shape::of(v)))
                    .collect(),
            ),
            // A list keeps its length and the join of its items' shapes, so an index into it is bounded.
            Value::List(items) => {
                // Seeded from the first item, so items of records or lists keep their structure.
                let mut shapes = items.iter().map(Shape::of);
                let item = match shapes.next() {
                    None => Some(Shape::Leaf(0)),
                    Some(first) => shapes.try_fold(first, |acc, s| acc.join(&s)),
                };
                match (u64::try_from(items.len()), item) {
                    (Ok(max), Some(item)) => Shape::List {
                        max,
                        item: Box::new(item),
                        cap: Some(crate::tariff::logical_size(value)),
                    },
                    _ => Shape::Leaf(crate::tariff::logical_size(value)),
                }
            }
            other => Shape::Leaf(crate::tariff::logical_size(other)),
        }
    }

    /// Whether a value lies within this shape: a leaf by its logical size, a record field by field with
    /// the same fields, a list by its length and each item.
    #[must_use]
    pub fn fits(&self, value: &Value) -> bool {
        match (self, value) {
            (Shape::Leaf(n), v) => crate::tariff::logical_size(v) <= *n,
            (Shape::Record(shape), Value::Record(fields)) => {
                shape.keys().eq(fields.keys())
                    && shape.values().zip(fields.values()).all(|(s, v)| s.fits(v))
            }
            (Shape::List { max, item, .. }, Value::List(items)) => {
                u64::try_from(items.len()).is_ok_and(|n| n <= *max)
                    && self
                        .bytes()
                        .is_some_and(|b| crate::tariff::logical_size(value) <= b)
                    && items.iter().all(|v| item.fits(v))
            }
            _ => false,
        }
    }

    /// Whether every value of `other` lies within this shape.
    #[must_use]
    pub fn covers(&self, other: &Shape) -> bool {
        match (self, other) {
            (Shape::Leaf(n), o) => o.bytes().is_some_and(|b| b <= *n),
            (Shape::Record(a), Shape::Record(b)) => {
                a.keys().eq(b.keys()) && a.values().zip(b.values()).all(|(x, y)| x.covers(y))
            }
            (
                Shape::List {
                    max: m, item: x, ..
                },
                Shape::List {
                    max: n, item: y, ..
                },
            ) => {
                n <= m
                    && x.covers(y)
                    && matches!((self.bytes(), other.bytes()), (Some(mine), Some(theirs)) if theirs <= mine)
            }
            _ => false,
        }
    }

    /// The least shape that covers both: fieldwise for records with the same fields, otherwise a leaf of
    /// the larger size. `None` on overflow.
    #[must_use]
    pub fn join(&self, other: &Shape) -> Option<Shape> {
        match (self, other) {
            (Shape::Record(a), Shape::Record(b)) if a.keys().eq(b.keys()) => a
                .iter()
                .zip(b.values())
                .map(|((k, x), y)| Some((k.clone(), x.join(y)?)))
                .collect::<Option<_>>()
                .map(Shape::Record),
            (
                Shape::List {
                    max: m,
                    item: x,
                    cap: cap_a,
                },
                Shape::List {
                    max: n,
                    item: y,
                    cap: cap_b,
                },
            ) => Some(Shape::List {
                max: (*m).max(*n),
                item: Box::new(x.join(y)?),
                // Each side's bytes are within its own bytes bound, so the larger of the two caps the join; with
                // neither side capped, max items of the joined item already covers both.
                cap: if cap_a.is_some() || cap_b.is_some() {
                    Some(self.bytes()?.max(other.bytes()?))
                } else {
                    None
                },
            }),
            (a, b) => Some(Shape::Leaf(a.bytes()?.max(b.bytes()?))),
        }
    }
}

/// A step's operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Op {
    /// A constant.
    Const(Value),
    /// A checked arithmetic intrinsic over two bindings.
    Arith(ArithOp, IntTy, String, String),
    /// A comparison intrinsic over two bindings.
    Cmp(CmpOp, String, String),
    /// A declared failure with a code.
    Fail(String),
    /// A guard on a boolean binding; binds nothing.
    Require(String),
    /// A branch on a boolean binding.
    If(String, Region, Region),
    /// A bounded loop of a static number of rounds, optionally folding.
    Loop {
        /// The static round count.
        rounds: u32,
        /// The index name bound in the body.
        index: String,
        /// The body.
        body: Region,
        /// The fold, if any.
        fold: Option<Fold>,
    },
    /// A call of a function with argument bindings.
    Call(Rc<Function>, Vec<String>),
    /// A typed read of a mutable slot.
    Read(Vec<KeyPart>, Ty),
    /// An absence check of a mutable slot.
    Has(Vec<KeyPart>),
    /// A typed read of one stored `Bytes` atom (typed-atom profile only).
    ReadAtom {
        /// The binding that holds the typed address.
        address: String,
        /// The declared maximum payload length `M`, in bytes. A stored value longer than this is never
        /// delivered.
        max_bytes: u64,
    },
    /// A staged write of a binding to a slot, after the named effects.
    Write {
        /// The target slot key.
        key: Vec<KeyPart>,
        /// The binding written.
        value: String,
        /// The declared type.
        ty: Ty,
        /// Effect edges: earlier writes this one follows.
        after: Vec<String>,
    },
    /// A record literal of named fields, each from a binding (effect profile only).
    RecordLit(Vec<(String, String)>),
    /// The named field of a record binding (effect profile only).
    Project(String, String),
    /// The length of a list binding, a `U64` (effect profile only).
    ListLen(String),
    /// The element of a list binding at a `U64` index binding (effect profile only).
    ListAt(String, String),
    /// An outgoing-edge scan from the source the binding names (effect profile only). It delivers a list of
    /// at most `max_items` items, each within the `item` shape.
    ScanEdges {
        /// The binding that names the scan's source.
        source: String,
        /// The most items the scan delivers.
        max_items: u64,
        /// The static shape of one item.
        item: Shape,
    },
}

/// A step: a site, the name it binds (none for `Require`), and its operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// The source site.
    pub site: Site,
    /// The bound name; empty for `Require`.
    pub name: String,
    /// The operation.
    pub op: Op,
}

/// A sequence of steps and an optional result binding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    /// Steps in source order.
    pub steps: Vec<Step>,
    /// The result binding, if any.
    pub result: Option<String>,
}

/// A function with parameters and a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    /// Parameter names.
    pub params: Vec<String>,
    /// The body.
    pub body: Region,
}

/// A compiled plan: a name, parameters and a body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// The plan name.
    pub name: String,
    /// Invocation parameters.
    pub params: Vec<String>,
    /// The body.
    pub body: Region,
}

impl Op {
    /// The bindings this operation consumes from its environment: its data and effect edges.
    /// Whether a step with this operation binds its name. A `require` binds none (Section 2.2); every
    /// other step binds its name, whatever its text. The evaluator and the static role checks share this
    /// rule, so admission and evaluation agree on what each name denotes.
    pub(crate) fn binds_name(&self) -> bool {
        !matches!(self, Op::Require(_))
    }

    pub(crate) fn inputs(&self) -> Vec<&str> {
        match self {
            Op::Const(_) | Op::Fail(_) | Op::Loop { fold: None, .. } => Vec::new(),
            Op::RecordLit(fields) => fields.iter().map(|(_, b)| b.as_str()).collect(),
            Op::Project(r, _) | Op::ListLen(r) => vec![r.as_str()],
            Op::ListAt(l, i) => vec![l.as_str(), i.as_str()],
            Op::ScanEdges { source, .. } => vec![source.as_str()],
            Op::Arith(_, _, a, b) | Op::Cmp(_, a, b) => vec![a.as_str(), b.as_str()],
            Op::Require(c) | Op::If(c, _, _) | Op::ReadAtom { address: c, .. } => vec![c.as_str()],
            Op::Loop { fold: Some(f), .. } => vec![f.init.as_str()],
            Op::Call(_, args) => args.iter().map(String::as_str).collect(),
            Op::Read(key, _) | Op::Has(key) => refs(key),
            Op::Write {
                key, value, after, ..
            } => {
                let mut v = refs(key);
                v.push(value.as_str());
                v.extend(after.iter().map(String::as_str));
                v
            }
        }
    }
}

fn refs(key: &[KeyPart]) -> Vec<&str> {
    key.iter()
        .filter_map(|p| match p {
            KeyPart::Ref(n) => Some(n.as_str()),
            KeyPart::Text(_) => None,
        })
        .collect()
}

/// Render a slot key by concatenating its fragments (Section 2.8); the selector is evaluated in the core,
/// never by the adapter. `None` if a referenced value is not a key fragment: `Unit`, `List`, `Bytes` and a typed
/// address are not.
pub(crate) fn render_key(key: &[KeyPart], args: &[Value]) -> Option<String> {
    let mut refs = args.iter();
    let mut out = String::new();
    for part in key {
        match part {
            KeyPart::Text(t) => out.push_str(t),
            KeyPart::Ref(_) => match refs.next()? {
                Value::U64(v) => out.push_str(&v.to_string()),
                Value::I8(v) => out.push_str(&v.to_string()),
                Value::Bool(b) => out.push_str(&b.to_string()),
                Value::Str(s) => out.push_str(s),
                Value::Unit
                | Value::List(_)
                | Value::Bytes(_)
                | Value::Address(_)
                | Value::Record(_) => return None,
            },
        }
    }
    Some(out)
}

/// Whether text is a canonical slot spelling (Section 2.8): one or more non-empty components joined by one
/// `/`, with no leading, trailing or doubled separator.
#[must_use]
pub fn canonical_slot(text: &str) -> bool {
    text.split('/').all(|component| !component.is_empty())
}

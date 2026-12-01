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
                Value::Unit | Value::List(_) | Value::Bytes(_) | Value::Address(_) => return None,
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

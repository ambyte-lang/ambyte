//! This module owns the semantic profiles: which plan, primitive and observation versions run together.
//!
//! A context pins a profile through three entries of its semantic versions. The first profile is the one
//! Core Semantics v0 specifies. The typed-atom profile adds `Bytes` values, typed addresses and the typed
//! atom read; it is a new version of all three parts, not an extension of the first. A plan or an argument
//! that uses a typed-atom construct under the first profile is rejected, and a typed-atom observation is
//! encoded under its own version, so a digest of one profile is never a digest of the other.

use std::collections::BTreeMap;

use crate::ir::{Op, Program, Region, Ty, Value};

/// The semantic-versions key of the plan format.
pub const PLAN_KEY: &str = "ambyte-oracle-ir";
/// The semantic-versions key of the primitive and intrinsic semantics.
pub const PRIMITIVES_KEY: &str = "ambyte-oracle-primitives";
/// The semantic-versions key of the canonical observation encoding.
pub const OBSERVATION_KEY: &str = "ambyte-oracle-observation";

/// A pinned set of plan, primitive and observation versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Plan 1, primitives 1, observation encoding 0: Core Semantics v0.
    First,
    /// Plan 2, primitives 2, observation encoding 1: adds `Bytes`, typed addresses and typed atom reads.
    TypedAtoms,
    /// Plan 3, primitives 3, observation encoding 2: the typed-atom constructs plus records, projections,
    /// list length and index and edge scans, priced under `ambyte-tariff/3` (effect programs such as
    /// Echo's `link`).
    Effects,
}

/// Semantic versions that name no supported profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownVersions {
    /// The key whose version fits neither profile.
    pub key: &'static str,
    /// The version found under that key, if any.
    pub found: Option<String>,
}

/// A construct that exists only in the typed-atom profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Construct {
    /// A `Bytes` value.
    BytesValue,
    /// A typed-address value.
    AddressValue,
    /// The `Bytes` type.
    BytesType,
    /// A typed atom read.
    AtomRead,
    /// A record, projection, list operation or edge scan (effect profile only).
    EffectOp,
}

impl Profile {
    /// The three version entries of this profile: plan, primitives, observation encoding.
    #[must_use]
    pub fn versions(self) -> [(&'static str, &'static str); 3] {
        match self {
            Profile::First => [
                (PLAN_KEY, "1"),
                (PRIMITIVES_KEY, "1"),
                (OBSERVATION_KEY, "0"),
            ],
            Profile::TypedAtoms => [
                (PLAN_KEY, "2"),
                (PRIMITIVES_KEY, "2"),
                (OBSERVATION_KEY, "1"),
            ],
            Profile::Effects => [
                (PLAN_KEY, "3"),
                (PRIMITIVES_KEY, "3"),
                (OBSERVATION_KEY, "2"),
            ],
        }
    }

    /// The profile a set of semantic versions pins.
    ///
    /// The typed-atom profile must be pinned by all three entries. The first profile is pinned by entries
    /// that are absent or carry its own versions, because contexts older than the typed-atom profile name
    /// the plan version only.
    ///
    /// # Errors
    ///
    /// [`UnknownVersions`] for any other combination, including a mixture of the two profiles.
    pub fn of(versions: &BTreeMap<String, String>) -> Result<Self, UnknownVersions> {
        let found = |key: &str| versions.get(key).map(String::as_str);
        for profile in [Profile::TypedAtoms, Profile::Effects] {
            if profile
                .versions()
                .iter()
                .all(|(key, version)| found(key) == Some(*version))
            {
                return Ok(profile);
            }
        }
        match Profile::First
            .versions()
            .into_iter()
            .find(|(key, version)| found(key).is_some_and(|v| v != *version))
        {
            None => Ok(Profile::First),
            Some((key, _)) => Err(UnknownVersions {
                key,
                found: found(key).map(str::to_owned),
            }),
        }
    }
}

/// The first effect-profile construct in a plan, if it has one: the typed-atom profile refuses these.
pub(crate) fn effect_op_in_plan(plan: &Program) -> bool {
    fn region(r: &Region) -> bool {
        r.steps.iter().any(|s| match &s.op {
            Op::RecordLit(_)
            | Op::Project(..)
            | Op::ListLen(_)
            | Op::ListAt(..)
            | Op::ScanEdges { .. }
            | Op::Read(_, Ty::Record)
            | Op::Write { ty: Ty::Record, .. } => true,
            Op::Const(v) => record_in_value(v),
            Op::If(_, a, b) => region(a) || region(b),
            Op::Loop { body, .. } => region(body),
            Op::Call(f, _) => region(&f.body),
            _ => false,
        })
    }
    region(&plan.body)
}

/// Whether a value holds a record at any depth: records are effect-profile values.
pub(crate) fn record_in_value(value: &Value) -> bool {
    match value {
        Value::Record(_) => true,
        Value::List(items) => items.iter().any(record_in_value),
        _ => false,
    }
}

/// The first typed-atom construct in a plan, in source order, if it has one.
pub(crate) fn construct_in_plan(plan: &Program) -> Option<Construct> {
    construct_in_region(&plan.body)
}

/// The first typed-atom construct among argument values, if there is one.
pub(crate) fn construct_in_values<'v>(
    values: impl IntoIterator<Item = &'v Value>,
) -> Option<Construct> {
    values.into_iter().find_map(construct_in_value)
}

fn construct_in_value(value: &Value) -> Option<Construct> {
    match value {
        Value::Bytes(_) => Some(Construct::BytesValue),
        Value::Address(_) => Some(Construct::AddressValue),
        Value::List(items) => construct_in_values(items),
        Value::Record(_) => Some(Construct::EffectOp),
        Value::Unit | Value::I8(_) | Value::U64(_) | Value::Bool(_) | Value::Str(_) => None,
    }
}

fn construct_in_region(region: &Region) -> Option<Construct> {
    region.steps.iter().find_map(|step| match &step.op {
        Op::Const(value) => construct_in_value(value),
        Op::ReadAtom { .. } => Some(Construct::AtomRead),
        Op::Read(_, Ty::Bytes) | Op::Write { ty: Ty::Bytes, .. } => Some(Construct::BytesType),
        Op::If(_, then, orelse) => {
            construct_in_region(then).or_else(|| construct_in_region(orelse))
        }
        Op::Loop { body, .. } => construct_in_region(body),
        Op::Call(function, _) => construct_in_region(&function.body),
        Op::Read(_, Ty::Record)
        | Op::Write { ty: Ty::Record, .. }
        | Op::RecordLit(_)
        | Op::Project(..)
        | Op::ListLen(_)
        | Op::ListAt(..)
        | Op::ScanEdges { .. } => Some(Construct::EffectOp),
        Op::Arith(..)
        | Op::Cmp(..)
        | Op::Fail(_)
        | Op::Require(_)
        | Op::Read(..)
        | Op::Has(_)
        | Op::Write { .. } => None,
    })
}

//! A reference evaluator ("oracle") for the draft Ambyte evaluation contract. It is not the Ambyte
//! implementation and does not depend on the compiler crates: it keeps its own small plan representation.
//!
//! The boundary is hexagonal. The driving call is [`evaluate`]. The driven ports are [`Basis`] (bounded reads
//! of one pinned snapshot) and [`Intrinsics`] (precisely identified operations). [`AdmittedContext`] is
//! immutable admission data. The meter, dependency recorder, failure collection and proposal builder are
//! plain core-owned internals, and the [`Observation`] comes back as owned data.
//!
//! Conformance claim: conforming adapters given the same pinned inputs produce the same canonical
//! observation. Purity alone does not establish that, and the traits do not enforce purity.
//!
//! [`harness`] is a host model (queueing, exact-basis freshness, conflict keys, tick capacity, duplicate-target
//! refusal, settlement) over an in-memory store, with in-memory adapters for both ports.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod atom;
pub mod context;
mod evaluator;
mod fault;
pub mod harness;
pub mod ir;
pub mod observation;
pub mod package;
pub mod ports;
pub mod profile;
pub mod roles;
pub mod schedule;
pub mod static_bound;
pub mod tariff;

pub use context::{AdmittedContext, Capability, Invocation};
pub use evaluator::evaluate;
pub use observation::Observation;
pub use ports::{Basis, Intrinsics};

#[cfg(test)]
mod tests;

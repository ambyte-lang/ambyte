//! This module owns the immutable admission facts and the invocation an evaluation is driven with.

use std::collections::{BTreeMap, BTreeSet};

use crate::ir::{Program, Value};
use crate::ports::BasisId;
use crate::static_bound::{self, BoundError};
use crate::tariff::Tariff;

/// An authority a plan may need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Read or absence-check mutable slots.
    ReadSlots,
    /// Stage writes to mutable slots.
    WriteSlots,
}

/// Admission facts: authority grant, semantic versions, pinned tariff, static bound. Plain data, not a callback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdmittedContext {
    grant: BTreeSet<Capability>,
    semantic_versions: BTreeMap<String, String>,
    tariff: Tariff,
    static_bound: u64,
}

/// Why a plan could not be admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdmissionError {
    /// The plan needs a capability the grant lacks.
    CapabilityNotGranted(Capability),
    /// The static bound could not be computed.
    Bound(BoundError),
}

impl AdmittedContext {
    /// Admit a plan: check its capabilities against the grant and compute its static bound under the tariff.
    ///
    /// # Errors
    ///
    /// [`AdmissionError`] if a needed capability is not granted or the bound cannot be computed.
    pub fn admit(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
    ) -> Result<Self, AdmissionError> {
        let bound = static_bound::program_bound(plan, &tariff).map_err(AdmissionError::Bound)?;
        if let Some(missing) = static_bound::needed_capabilities(plan)
            .difference(&grant)
            .next()
        {
            return Err(AdmissionError::CapabilityNotGranted(*missing));
        }
        Ok(Self::with_bound(
            grant,
            semantic_versions,
            tariff,
            bound.charge,
        ))
    }

    /// Build a context with an explicit bound, for hosts that received the bound from elsewhere.
    #[must_use]
    pub fn with_bound(
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
        static_bound: u64,
    ) -> Self {
        Self {
            grant,
            semantic_versions,
            tariff,
            static_bound,
        }
    }

    /// The granted capabilities.
    #[must_use]
    pub fn grant(&self) -> &BTreeSet<Capability> {
        &self.grant
    }

    /// The semantic versions the plan was admitted under.
    #[must_use]
    pub fn semantic_versions(&self) -> &BTreeMap<String, String> {
        &self.semantic_versions
    }

    /// The pinned tariff.
    #[must_use]
    pub fn tariff(&self) -> &Tariff {
        &self.tariff
    }

    /// The admitted static bound on the semantic charge.
    #[must_use]
    pub fn static_bound(&self) -> u64 {
        self.static_bound
    }
}

/// An invocation: arguments and the basis it names (W1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    /// Argument values by parameter name.
    pub args: BTreeMap<String, Value>,
    /// The exact basis the invocation is built against.
    pub basis: BasisId,
}

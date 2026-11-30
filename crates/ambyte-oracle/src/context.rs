//! This module owns the immutable admission facts and the invocation an evaluation is driven with.

use std::collections::{BTreeMap, BTreeSet};

use crate::ir::{Program, Value};
use crate::ports::BasisId;
use crate::profile::{self, Construct, Profile, UnknownVersions};
use crate::roles::{self, RoleRefusal};
use crate::static_bound::{self, BoundError};
use crate::tariff::Tariff;

/// An authority a plan may need.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Capability {
    /// Read or absence-check mutable slots.
    ReadSlots,
    /// Stage writes to mutable slots.
    WriteSlots,
    /// Read typed atoms (typed-atom profile).
    ReadAtoms,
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
    /// The semantic versions name no supported profile.
    Versions(UnknownVersions),
    /// The plan uses a construct the pinned profile does not have.
    NotInProfile(Construct),
    /// A typed-atom plan breaks one of the static role checks S1 to S8 (specification Section 1.5, rule P1).
    Role(RoleRefusal),
}

impl AdmittedContext {
    /// Admit a plan: check it against the pinned profile and the grant, and compute its static bound under
    /// the tariff.
    ///
    /// # Errors
    ///
    /// [`AdmissionError`] if the versions name no profile, the plan uses a construct outside the pinned
    /// profile or breaks a static role check of the typed-atom profile, a needed capability is not granted or the bound cannot be computed.
    pub fn admit(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
    ) -> Result<Self, AdmissionError> {
        match Profile::of(&semantic_versions).map_err(AdmissionError::Versions)? {
            Profile::First => {
                if let Some(construct) = profile::construct_in_plan(plan) {
                    return Err(AdmissionError::NotInProfile(construct));
                }
            }
            Profile::TypedAtoms => roles::check(plan).map_err(AdmissionError::Role)?,
        }
        let bound = static_bound::program_bound(plan, &tariff).map_err(AdmissionError::Bound)?;
        if let Some(missing) = static_bound::needed_capabilities(plan)
            .difference(&grant)
            .next()
        {
            return Err(AdmissionError::CapabilityNotGranted(*missing));
        }
        Ok(Self::with_bound_unchecked(
            grant,
            semantic_versions,
            tariff,
            bound.charge,
        ))
    }

    /// Build a context with an explicit bound, for hosts that received the bound from elsewhere. This is an
    /// UNCHECKED interface: it performs none of [`AdmittedContext::admit`]'s checks.
    ///
    /// Precondition: the plan that will be evaluated under this context has passed the pinned profile's
    /// admission checks, including, for the typed-atom profile, the static role checks S1 to S8 and the full
    /// version set of rule P5 (specification Section 1.5). The context is not bound to a plan, so the
    /// evaluator cannot check that it is.
    ///
    /// An evaluation entered here with a plan those checks would refuse is outside the admitted path
    /// (specification Section 1.5, "Unchecked entry"): the static rules do not govern its result, though
    /// every firing rule still applies to what fires. The evaluator still reports a violation for a
    /// capability the grant lacks, a basis mismatch and a malformed plan.
    #[must_use]
    pub fn with_bound_unchecked(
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

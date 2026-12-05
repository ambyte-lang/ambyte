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
    input_shapes: BTreeMap<String, crate::ir::Shape>,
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
    /// A typed-atom plan breaks one of the static role checks S1 to S8 (specification Section 1.5, rule P1),
    /// or, as an inherited check of Section 2.2's step form, has a `require` that carries a name
    /// (`RoleCheck::NamedRequire`).
    Role(RoleRefusal),
    /// The tariff is not the one the pinned profile's version set names (rule P5): the typed-atom profile
    /// pins `ambyte-tariff/2`. Carries the tariff version found.
    TariffNotInProfile(String),
}

/// The tariff the typed-atom profile's version set pins (specification Section 1.5, TA-Scope and rule P5).
const TYPED_ATOM_TARIFF: &str = "ambyte-tariff/2";
/// The tariff the effect profile pins.
const EFFECT_TARIFF: &str = "ambyte-tariff/3";

/// Whether admission enforces the typed-atom profile's tariff pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TariffPin {
    /// The public admission.
    Enforced,
    /// The test-only fixture route.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "constructed only by the test-only fixture route")
    )]
    FixtureAccepted,
}

impl AdmittedContext {
    /// Admit a plan. This is the checked admission, and it performs exactly these checks, in order:
    ///
    /// 1. the semantic versions pin a supported profile (`Profile::of`);
    /// 2. under the first profile, the plan uses no typed-atom construct; under the typed-atom profile, the
    ///    tariff is `ambyte-tariff/2`, and then, step by step in source order (`roles::check`), no `require`
    ///    carries a name (Section 2.2's step form, an inherited check) and the plan passes the eight
    ///    profile-specific role checks S1 to S8;
    /// 3. every charged event has a price and the static bound does not overflow;
    /// 4. the grant holds every capability the plan needs.
    ///
    /// It does not check the first profile's tariff, a host-profile pin (the API has none), the delegated
    /// budget, or Section 2.2's well-formedness rules beyond the named-`require` check and those S1 to S8
    /// cover. Of those inherited rules, rules 6 and 7 are checked when evaluation starts; names in scope are
    /// checked as each region is instantiated (the top region when evaluation starts, a nested region when its
    /// `if`, loop or call fires, so an unbound name in a region never entered is never checked); rule 5's
    /// operand, condition and value types are checked at firing; and call arity, unique sites and rule 4's
    /// `after` names are checked nowhere. The oracle topic shelf's table "Admission rules and
    /// where the oracle enforces them" gives each rule and where it is enforced.
    ///
    /// # Errors
    ///
    /// [`AdmissionError`] for the first check that fails.
    pub fn admit(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
    ) -> Result<Self, AdmissionError> {
        Self::admit_under(
            plan,
            grant,
            semantic_versions,
            tariff,
            TariffPin::Enforced,
            &BTreeMap::new(),
        )
    }

    /// [`AdmittedContext::admit`] with the maximum logical size of each invocation parameter, which the
    /// static bound under `ambyte-tariff/3` needs for every event that touches a parameter.
    ///
    /// # Errors
    ///
    /// [`AdmissionError`] for the first check that fails.
    pub fn admit_with_input_sizes(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
        input_sizes: &BTreeMap<String, crate::ir::Shape>,
    ) -> Result<Self, AdmissionError> {
        Self::admit_under(
            plan,
            grant,
            semantic_versions,
            tariff,
            TariffPin::Enforced,
            input_sizes,
        )
    }

    /// TEST FIXTURES ONLY, NOT THE PUBLIC ADMISSION: [`AdmittedContext::admit`] with every check except rule
    /// P5's tariff pin, so that a test can cost a typed-atom plan under a synthetic tariff (the flat reading
    /// of tariff 1, or the draft structure of tariff 2 under test coefficients).
    #[cfg(test)]
    pub(crate) fn admit_with_fixture_tariff(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
    ) -> Result<Self, AdmissionError> {
        Self::admit_under(
            plan,
            grant,
            semantic_versions,
            tariff,
            TariffPin::FixtureAccepted,
            &BTreeMap::new(),
        )
    }

    fn admit_under(
        plan: &Program,
        grant: BTreeSet<Capability>,
        semantic_versions: BTreeMap<String, String>,
        tariff: Tariff,
        pin: TariffPin,
        input_sizes: &BTreeMap<String, crate::ir::Shape>,
    ) -> Result<Self, AdmissionError> {
        match Profile::of(&semantic_versions).map_err(AdmissionError::Versions)? {
            Profile::First => {
                if let Some(construct) = profile::construct_in_plan(plan) {
                    return Err(AdmissionError::NotInProfile(construct));
                }
            }
            Profile::TypedAtoms => {
                // Rule P5: the typed-atom version set pins `ambyte-tariff/2` (TA-Scope).
                if pin == TariffPin::Enforced && tariff.version() != TYPED_ATOM_TARIFF {
                    return Err(AdmissionError::TariffNotInProfile(
                        tariff.version().to_owned(),
                    ));
                }
                if profile::effect_op_in_plan(plan) {
                    return Err(AdmissionError::NotInProfile(profile::Construct::EffectOp));
                }
                roles::check(plan).map_err(AdmissionError::Role)?;
            }
            // The effect profile pins `ambyte-tariff/3` (`docs/design/ambyte-tariff-3-decision.md`). The
            // typed-atom role checks S1 to S8 are not applied: records and lists of new kinds are its point.
            Profile::Effects => {
                if pin == TariffPin::Enforced && tariff.version() != EFFECT_TARIFF {
                    return Err(AdmissionError::TariffNotInProfile(
                        tariff.version().to_owned(),
                    ));
                }
            }
        }
        let bound = static_bound::program_bound_with_inputs(plan, &tariff, input_sizes)
            .map_err(AdmissionError::Bound)?;
        if let Some(missing) = static_bound::needed_capabilities(plan)
            .difference(&grant)
            .next()
        {
            return Err(AdmissionError::CapabilityNotGranted(*missing));
        }
        let mut context =
            Self::with_bound_unchecked(grant, semantic_versions, tariff, bound.charge);
        context.input_shapes = input_sizes.clone();
        Ok(context)
    }

    /// Build a context with an explicit bound, for hosts that received the bound from elsewhere. This is an
    /// UNCHECKED interface: it performs none of [`AdmittedContext::admit`]'s checks.
    ///
    /// Precondition: the plan that will be evaluated under this context has passed the pinned profile's
    /// admission checks, including, for the typed-atom profile, the static role checks S1 to S8 and rule P5's
    /// version set (specification Section 1.5). The context is not bound to a plan, so the
    /// evaluator cannot check that it is.
    ///
    /// An evaluation entered here with a plan those checks would refuse is outside the admitted path
    /// (specification Section 1.5, "Unchecked entry"): the static rules do not govern its result, though
    /// every firing rule still applies to what fires. Before any step, the evaluator still reports a violation
    /// for an unsupported version set, a typed-atom construct or argument under the first profile, a
    /// capability the grant lacks, a basis mismatch, well-formedness rules 6 and 7, and a missing argument.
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
            input_shapes: BTreeMap::new(),
        }
    }

    /// The parameter shapes the bound was computed with; the evaluator refuses an argument outside them.
    #[must_use]
    pub fn input_shapes(&self) -> &BTreeMap<String, crate::ir::Shape> {
        &self.input_shapes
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

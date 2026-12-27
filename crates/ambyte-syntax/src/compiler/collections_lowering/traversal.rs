//! This module owns lowering one complete, bounded snapshot traversal.
//!
//! The result is compiler data. Its support is an obligation for a target to
//! corroborate at the indicated basis, never a proof of a current observation.
//! It deliberately does not pass through the older slot-only wire codec.

mod offer;
pub use offer::{Offer, OfferError};

use super::{
    check_boundaries, collections_features_used, contract, digest_core_module, evaluate, field_of,
    leaf_work, leaves, owner_path, parse_sha256, payload, requirement, Basis, CanonicalValue,
    Collection, CollectionsCapabilityFailure, CollectionsContractHeader, CompilerContext, Contract,
    CoreExpr, CoreModule, CoreValue, Leaf, Limits, Operation, Place, Request, ResourceRef,
    SlotCandidateBinding, SlotLoweringError as Error, SlotLoweringErrorKind as K, SlotOp, Static,
    SupportFact, SupportKey, TypedValue, COLLECTIONS_LAWPACK,
};
use crate::canonical::encode_canonical_cbor;
use crate::collections_artifact::{SupportKind, SupportSubject};
use crate::collections_capability::check_traversal_offer;
use crate::core_ir::CoreImportKind;

// These bounds are part of the pinned traversal lawpack's type definitions.
const MANIFEST: &str = "sha256:c1323952a5bf8c45a19cf53e91d93bcc5503395e3e6186296919791587b8e1b4";
pub(super) const MAX_ENTRIES: usize = 8;
pub(super) const MAX_KEY: usize = 32;
pub(super) const MAX_PAYLOAD: usize = 256;
pub(super) const MAX_OWNER: usize = 4;
pub(super) const MAX_FIELD: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    All,
    Equal,
    RemoveEqual,
}

/// An entry's key is its storage key, independent of its payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Key bytes supplied by the collection.
    pub key: Vec<u8>,
    /// Opaque payload bytes, never interpreted as a key.
    pub value: Vec<u8>,
}

/// Target claims about the range, before filtering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Observation {
    /// The ordered membership extent and one payload per member.
    Complete {
        /// Every storage key in canonical order, including excluded members.
        membership: Vec<Vec<u8>>,
        /// Each inspected key and its stored value, in membership order.
        inspected: Vec<Entry>,
    },
    /// A partial scan cannot establish absence.
    Incomplete,
    /// The target has no observation authority for this collection.
    Unavailable,
}

/// The target's range reading. The compiler checks its shape and binding only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Must match the operation's entire basis.
    pub basis: Basis,
    /// Must match the resolved authored focus.
    pub collection: Collection,
    /// Coverage and raw observations.
    pub observation: Observation,
}

/// A traversal requirement and its evidence obligations for a single intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traversal {
    requirement: CollectionsContractHeader,
    operation: Operation,
    basis: Basis,
    collection: Collection,
    limits: Limits,
    equal: Option<TypedValue>,
    inspected: Vec<Entry>,
    entries: Vec<Entry>,
    removals: Vec<Place>,
    support: Vec<SupportFact>,
    work_used: u64,
    reading_work: u64,
}

impl Traversal {
    /// Source identity and intent whose result consumes the bounded list.
    #[must_use]
    pub const fn operation(&self) -> &Operation {
        &self.operation
    }

    /// The one basis shared by every inspection and proposed removal.
    #[must_use]
    pub const fn basis(&self) -> &Basis {
        &self.basis
    }

    /// The collection scanned, even for an empty reading.
    #[must_use]
    pub const fn collection(&self) -> &Collection {
        &self.collection
    }

    /// The explicit operation limits supplied by the target.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// Match this exact payload, or select all entries when absent.
    #[must_use]
    pub const fn equal(&self) -> Option<&TypedValue> {
        self.equal.as_ref()
    }

    /// The complete membership and payloads the target must corroborate.
    #[must_use]
    pub fn inspected(&self) -> &[Entry] {
        &self.inspected
    }

    /// Ordered values supplied to the source effect, with no observation authority.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Ordered places proposed for removal at this basis.
    #[must_use]
    pub fn removals(&self) -> &[Place] {
        &self.removals
    }

    /// Every range, owner, slot and children fact required for corroboration.
    #[must_use]
    pub fn support(&self) -> &[SupportFact] {
        &self.support
    }

    pub(crate) const fn reading_work(&self) -> u64 {
        self.reading_work
    }

    /// Reference preparation work, excluding target admission.
    #[must_use]
    pub const fn work_used(&self) -> u64 {
        self.work_used
    }

    /// Required features and exact semantic binding.
    #[must_use]
    pub const fn requirement(&self) -> &CollectionsContractHeader {
        &self.requirement
    }

    /// Check compatibility before emission. This grants no observation authority.
    ///
    /// # Errors
    /// Refuses a foreign target profile before negotiating features. Absent,
    /// malformed, semantically foreign and slot-only offers also fail.
    pub fn admit(
        &self,
        offer: Option<&Offer>,
    ) -> Result<AdmittedTraversal<'_>, CollectionsCapabilityFailure> {
        if offer.is_some_and(|o| o.profile != self.basis.root.target_profile) {
            return Err(CollectionsCapabilityFailure::profile_mismatch());
        }
        check_traversal_offer(&self.requirement, offer.map(|o| &o.header))?;
        Ok(AdmittedTraversal(self))
    }
}

fn invalid() -> Error {
    Error::new(K::InvalidTraversalEvidence, "invalid traversal evidence")
}
fn over() -> Error {
    Error::new(K::TraversalBound, "traversal exceeds its explicit limits")
}

fn check_focus(
    intent: &str,
    input: &CoreExpr,
    binding: &SlotCandidateBinding<'_>,
    contract: &Contract,
    snapshot: &Snapshot,
) -> Result<(), Error> {
    let b = &binding.basis;
    if b != &snapshot.basis {
        return Err(Error::new(K::BasisMismatch, "foreign snapshot"));
    }
    if b.snapshot.is_empty()
        || b.root.world.is_empty()
        || b.root.root.is_empty()
        || b.root.target_profile.id.is_empty()
        || b.evidence.ty.id.is_empty()
        || !matches!(&b.evidence.value, CanonicalValue::Bytes(anchor) if anchor.len()==32)
    {
        return Err(invalid());
    }
    let CoreExpr::Const(CoreValue::String(field)) = field_of(input, "field") else {
        return Err(Error::new(
            K::UnloweredPlace,
            "expected a literal collection field",
        ));
    };
    let Static::Value(owner @ CanonicalValue::Array(_)) =
        evaluate(&field_of(input, "owner"), binding.input)
    else {
        return Err(Error::new(K::InputMismatch, "missing input owner path"));
    };
    let c = &snapshot.collection;
    if c.owner.len() > MAX_OWNER
        || u64::try_from(c.owner.len()).map_err(|_| over())? > binding.limits.owner_depth
    {
        return Err(over());
    }
    if !matches!(&owner,CanonicalValue::Array(items) if items.len()==c.owner.len())
        || c.namespace != contract.namespace
        || c.root != b.root
        || c.field != field
        || field.is_empty()
        || field.len() > MAX_FIELD
        || c.owner != owner_path(intent, &owner, contract)?
        || c.owner.iter().any(|step| {
            step.field.is_empty()
                || step.field.len() > MAX_FIELD
                || !matches!(&step.key.value,CanonicalValue::Bytes(key) if key.len()<=MAX_KEY)
        })
    {
        return Err(invalid());
    }
    Ok(())
}

fn complete(snapshot: &Snapshot, limits: Limits) -> Result<&[Entry], Error> {
    let Observation::Complete {
        membership,
        inspected,
    } = &snapshot.observation
    else {
        return Err(Error::new(
            if snapshot.observation == Observation::Unavailable {
                K::UnavailableTraversal
            } else {
                K::IncompleteTraversal
            },
            "cannot use a partial or unavailable observation",
        ));
    };
    if membership.len() != inspected.len() {
        return Err(invalid());
    }
    let count = u64::try_from(inspected.len()).map_err(|_| over())?;
    if count > limits.scan || limits.requests == 0 || inspected.len() > MAX_ENTRIES {
        return Err(over());
    }
    // The key schema is fixed. Canonical byte strings sort by length, then bytes.
    if membership
        .windows(2)
        .any(|w| (w[0].len(), &w[0]) >= (w[1].len(), &w[1]))
        || membership
            .iter()
            .zip(inspected)
            .any(|(k, e)| k.len() > MAX_KEY || *k != e.key || e.value.len() > MAX_PAYLOAD)
    {
        return Err(invalid());
    }
    Ok(inspected)
}

pub(super) fn fact(
    binding: &SlotCandidateBinding<'_>,
    kind: SupportKind,
    subject: SupportSubject,
) -> Result<SupportFact, Error> {
    let key = SupportKey { kind, subject };
    let evidence = (binding.evidence)(&key);
    if evidence.ty.id.is_empty() || encode_canonical_cbor(&evidence.value).is_err() {
        return Err(invalid());
    }
    Ok(SupportFact {
        kind,
        subject: key.subject,
        evidence,
    })
}

fn select(
    plan: &mut Traversal,
    binding: &SlotCandidateBinding<'_>,
    contract: &Contract,
    mode: Mode,
) -> Result<(), Error> {
    use SupportKind as S;
    let c = &plan.collection;
    // Request, range, owner when present, then inspection and slot per member.
    let mut work = 2 + u64::from(!c.owner.is_empty());
    let mut requests = 1;
    let mut removal_work = 0;
    for item in &plan.inspected {
        work += 2;
        let place = Place {
            collection: c.clone(),
            key: TypedValue {
                ty: contract.ty("Key"),
                value: CanonicalValue::Bytes(item.key.clone()),
            },
        };
        if plan
            .equal
            .as_ref()
            .is_none_or(|p| matches!(&p.value, CanonicalValue::Bytes(v) if *v==item.value))
        {
            work += 1;
            plan.entries.push(item.clone());
            if mode == Mode::RemoveEqual {
                requests += 1;
                let removal = leaf_work(&Request::Remove(place.clone()));
                removal_work += removal;
                work += removal;
                plan.removals.push(place.clone());
            }
        }
        if work > plan.limits.work
            || requests > plan.limits.requests
            || u64::try_from(plan.entries.len()).map_err(|_| over())? > plan.limits.results
        {
            return Err(over());
        }
        plan.support
            .push(fact(binding, S::Slot, SupportSubject::Place(place))?);
    }
    if work > plan.limits.work {
        return Err(over());
    }
    plan.work_used = work;
    plan.reading_work = work - removal_work;
    plan.support.push(fact(
        binding,
        S::Range,
        SupportSubject::Collection(c.clone()),
    )?);
    if let Some(owner) = c.owner_place() {
        plan.support
            .push(fact(binding, S::Owner, SupportSubject::Place(owner))?);
    }
    for place in &plan.removals {
        plan.support.push(fact(
            binding,
            S::Children,
            SupportSubject::Place(place.clone()),
        )?);
    }
    Ok(())
}

/// Lower one straight-line traversal, optionally removing equal payloads.
/// The supplied Core must come from the supplied compiler context.
/// The target must check the complete range and all support before admission.
///
/// # Errors
/// Returns a stable lowering refusal for unsupported bodies, foreign evidence,
/// invalid source bindings, incomplete coverage or exceeded bounds.
pub fn lower_traversal(
    context: &CompilerContext,
    core: &CoreModule,
    intent: &str,
    binding: &SlotCandidateBinding<'_>,
    snapshot: &Snapshot,
) -> Result<Traversal, Error> {
    let operation = core
        .intents
        .get(intent)
        .ok_or_else(|| Error::new(K::UnknownIntent, intent))?;
    super::validate_source(context, core)?;
    let actions = leaves(context, intent, &operation.body)?;
    encode_canonical_cbor(binding.input)
        .map_err(|_| Error::new(K::InputMismatch, "invalid canonical input"))?;
    check_boundaries(intent, &actions, operation.basis.as_ref(), binding)?;
    let (mode, input) = match actions.as_slice() {
        [Leaf {
            op: SlotOp::Traverse(mode @ (Mode::All | Mode::Equal)),
            input,
        }] => (*mode, input),
        [Leaf {
            op: SlotOp::Traverse(Mode::RemoveEqual),
            input,
        }, Leaf {
            op: SlotOp::Commit, ..
        }] => (Mode::RemoveEqual, input),
        _ => {
            return Err(Error::new(
                K::SourceLaw,
                "expected one traversal and a commit only for removal",
            ))
        }
    };
    let contract = contract(context)?;
    if Some(contract.digest) != parse_sha256(MANIFEST)
        || !core.imports.iter().any(|i| {
            i.kind == CoreImportKind::Lawpack
                && i.resource.coordinate == COLLECTIONS_LAWPACK
                && i.resource.digest.as_deref() == Some(MANIFEST)
        })
    {
        return Err(Error::new(
            K::UnauthenticatedLawpack,
            "unexpected traversal lawpack",
        ));
    }
    check_focus(intent, input, binding, &contract, snapshot)?;
    let inspected = complete(snapshot, binding.limits)?;
    let equal = if mode == Mode::All {
        None
    } else {
        let value = payload(intent, input, binding, &contract)?;
        if !matches!(&value.value, CanonicalValue::Bytes(v) if v.len()<=MAX_PAYLOAD) {
            return Err(invalid());
        }
        Some(value)
    };
    let digest = digest_core_module(core).map_err(|_| Error::new(K::SourceLaw, "invalid Core"))?;
    let mut plan = Traversal {
        requirement: requirement(contract.digest, &collections_features_used(context, core)),
        operation: Operation {
            source_core: ResourceRef {
                id: core.coordinate.clone(),
                digest: *digest.bytes(),
            },
            intent: intent.into(),
        },
        basis: binding.basis.clone(),
        collection: snapshot.collection.clone(),
        limits: binding.limits,
        equal,
        inspected: inspected.to_vec(),
        entries: vec![],
        removals: vec![],
        support: vec![],
        work_used: 0,
        reading_work: 0,
    };
    select(&mut plan, binding, &contract, mode)?;
    Ok(plan)
}

/// A compiler contract compatible with the supplied target offer.
#[derive(Debug)]
pub struct AdmittedTraversal<'a>(&'a Traversal);

/// Canonical records for downstream independent verification.
#[derive(Debug, PartialEq, Eq)]
pub struct TraversalArtifacts {
    /// Reading of the selected entries with complete inspection support.
    pub reading: Vec<u8>,
    /// Iteration request and normalized proposed removals.
    pub candidate: Vec<u8>,
}

impl AdmittedTraversal<'_> {
    /// Emit both records together. Neither grants execution authority.
    ///
    /// # Errors
    /// Refuses a value that exceeds canonical encoding limits.
    pub fn encode(&self) -> Result<TraversalArtifacts, crate::canonical::CanonicalError> {
        crate::collections_artifact::encode_traversal(self.0)
    }
}

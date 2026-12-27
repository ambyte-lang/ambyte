//! This module owns the cross-field rules a slot artifact must satisfy without target state.
//!
//! It reconstructs what can be reconstructed from the artifact alone: the
//! normalized mutations from the requests, and the exact support keys each
//! request requires. It never verifies evidence; that is the target's job.

use std::collections::BTreeSet;

use super::error::{CollectionsArtifactError, CollectionsArtifactErrorKind as Kind};
use super::model::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsFeature,
    Description, Limits, Place, Reading, ReadingStatus, Request, RootOccurrence, Subject,
    SupportFact, SupportKey, SupportKind, SupportSubject,
};
use super::order::{place_key, support_key, PlaceKey, SubjectKey};

type Result<T> = std::result::Result<T, CollectionsArtifactError>;

fn fail(kind: Kind, detail: &str) -> CollectionsArtifactError {
    CollectionsArtifactError::new(kind, detail)
}

/// Contract checks on the feature list, then this codec's slot-only support.
pub(super) fn features(features: &[CollectionsFeature]) -> Result<()> {
    if features.len() > 3 {
        return Err(fail(Kind::TooManyFeatures, "more than three features"));
    }
    if features.windows(2).any(|w| w[0] >= w[1]) {
        return Err(fail(
            Kind::NonCanonicalFeatures,
            "features are not strictly increasing",
        ));
    }
    let has = |f| features.contains(&f);
    if has(CollectionsFeature::Traversal) && !has(CollectionsFeature::Slot) {
        return Err(fail(Kind::TraversalNeedsSlot, "traversal requires slot"));
    }
    if has(CollectionsFeature::Membership)
        || has(CollectionsFeature::Traversal)
        || has(CollectionsFeature::Content)
    {
        return Err(fail(
            Kind::UnsupportedFeature,
            "this codec carries the slot feature only",
        ));
    }
    Ok(())
}

fn require_slot(features: &[CollectionsFeature]) -> Result<()> {
    if features.contains(&CollectionsFeature::Slot) {
        Ok(())
    } else {
        Err(fail(
            Kind::UndeclaredFeature,
            "slot use requires the slot feature",
        ))
    }
}

fn same_root(root: &RootOccurrence, collection: &Collection) -> Result<()> {
    if &collection.root == root {
        Ok(())
    } else {
        Err(fail(Kind::ForeignRoot, "subject is outside the basis root"))
    }
}

fn subject_root(root: &RootOccurrence, subject: &Subject) -> Result<()> {
    match subject {
        Subject::Operation => Ok(()),
        Subject::Place(p) => same_root(root, &p.collection),
        Subject::Collection(c) => same_root(root, c),
        Subject::Support(k) => support_subject_root(root, &k.subject),
    }
}

fn support_subject_root(root: &RootOccurrence, subject: &SupportSubject) -> Result<()> {
    match subject {
        SupportSubject::Place(p) => same_root(root, &p.collection),
        SupportSubject::Collection(c) => same_root(root, c),
    }
}

fn owner_depth(limits: &Limits, collection: &Collection) -> Result<()> {
    let depth = u64::try_from(collection.owner.len()).unwrap_or(u64::MAX);
    if depth > limits.owner_depth {
        return Err(fail(Kind::BoundExceeded, "owner path exceeds ownerDepth"));
    }
    Ok(())
}

fn work(limits: &Limits, used: u64) -> Result<()> {
    if used > limits.work {
        return Err(fail(Kind::BoundExceeded, "workUsed exceeds the work limit"));
    }
    Ok(())
}

fn description(value: &Description) -> Result<()> {
    owner_depth(&value.limits, &value.place.collection)?;
    if value.permits.windows(2).any(|w| w[0] >= w[1]) {
        return Err(fail(Kind::Unordered, "permits are not strictly increasing"));
    }
    Ok(())
}

/// Sorted, unique support, returned as keys for completeness checks.
fn support_keys(support: &[SupportFact]) -> Result<Vec<(SupportKind, SubjectKey)>> {
    let mut keys = Vec::with_capacity(support.len());
    for fact in support {
        keys.push(support_key(fact.kind, &fact.subject)?);
    }
    if keys.windows(2).any(|w| w[0] >= w[1]) {
        return Err(fail(Kind::Unordered, "support is not sorted by unique key"));
    }
    Ok(keys)
}

/// The support keys an observation of `place` requires: its owner and its slot.
fn observation_keys(place: &Place, keys: &mut BTreeSet<(SupportKind, SubjectKey)>) -> Result<()> {
    if let Some(owner) = place.collection.owner_place() {
        keys.insert((SupportKind::Owner, SubjectKey::Place(place_key(&owner)?)));
    }
    keys.insert((SupportKind::Slot, SubjectKey::Place(place_key(place)?)));
    Ok(())
}

fn reading(features: &[CollectionsFeature], value: &Reading) -> Result<()> {
    require_slot(features)?;
    let root = &value.basis.root;
    same_root(root, &value.description.place.collection)?;
    for fact in &value.support {
        support_subject_root(root, &fact.subject)?;
    }
    if let ReadingStatus::Unavailable(s) | ReadingStatus::Incomplete(s) = &value.status {
        subject_root(root, s)?;
    }
    description(&value.description)?;
    work(&value.description.limits, value.work_used)?;
    let keys: BTreeSet<_> = support_keys(&value.support)?.into_iter().collect();
    let mut required = BTreeSet::new();
    observation_keys(&value.description.place, &mut required)?;
    let complete = matches!(
        value.status,
        ReadingStatus::Present(_) | ReadingStatus::Absent
    );
    let ok = if complete {
        keys == required
    } else {
        keys.is_subset(&required)
    };
    if !ok {
        return Err(fail(
            Kind::SupportMismatch,
            "support is not the slot observation's support",
        ));
    }
    Ok(())
}

struct RequestWalk<'a> {
    nodes: u64,
    max_group_depth: u64,
    exclusive: Vec<(PlaceKey, &'a Request)>,
    required: BTreeSet<(SupportKind, SubjectKey)>,
    places: Vec<&'a Place>,
}

impl<'a> RequestWalk<'a> {
    fn visit(&mut self, requests: &'a [Request], depth: u64) -> Result<()> {
        for request in requests {
            self.nodes = self.nodes.saturating_add(1);
            let place = match request {
                Request::Group(children) => {
                    let inner = depth.saturating_add(1);
                    self.max_group_depth = self.max_group_depth.max(inner);
                    self.visit(children, inner)?;
                    continue;
                }
                Request::Get(p)
                | Request::Add(p, _)
                | Request::Replace(p, _)
                | Request::Remove(p) => p,
            };
            self.places.push(place);
            observation_keys(place, &mut self.required)?;
            match request {
                Request::Add(..) | Request::Remove(_) => {
                    self.required.insert((
                        SupportKind::Range,
                        SubjectKey::Collection(super::order::collection_key(&place.collection)?),
                    ));
                    if matches!(request, Request::Remove(_)) {
                        self.required
                            .insert((SupportKind::Children, SubjectKey::Place(place_key(place)?)));
                    }
                }
                _ => {}
            }
            if !matches!(request, Request::Get(_)) {
                self.exclusive.push((place_key(place)?, request));
            }
        }
        Ok(())
    }
}

fn candidate(features: &[CollectionsFeature], value: &Candidate) -> Result<()> {
    let mut walk = RequestWalk {
        nodes: 0,
        max_group_depth: 0,
        exclusive: Vec::new(),
        required: BTreeSet::new(),
        places: Vec::new(),
    };
    walk.visit(&value.requests, 0)?;
    if !walk.places.is_empty() {
        require_slot(features)?;
    }
    let root = &value.basis.root;
    for place in &walk.places {
        same_root(root, &place.collection)?;
    }
    for fact in &value.support {
        support_subject_root(root, &fact.subject)?;
    }
    let limits = &value.limits;
    if walk.nodes > limits.requests || walk.max_group_depth > limits.group_depth {
        return Err(fail(
            Kind::BoundExceeded,
            "requests exceed the request or group limit",
        ));
    }
    for place in &walk.places {
        owner_depth(limits, &place.collection)?;
    }
    work(limits, value.work_used)?;
    let keys: BTreeSet<_> = support_keys(&value.support)?.into_iter().collect();

    let mut exclusive = walk.exclusive;
    exclusive.sort_by(|a, b| a.0.cmp(&b.0));
    if exclusive.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(fail(
            Kind::DuplicateMutation,
            "two exclusive requests name one place",
        ));
    }
    let normalized: Vec<&Request> = exclusive.iter().map(|(_, r)| *r).collect();
    if normalized.len() != value.mutations.len()
        || normalized
            .iter()
            .zip(&value.mutations)
            .any(|(a, b)| *a != b)
    {
        return Err(fail(
            Kind::MutationsMismatch,
            "mutations are not the normalized requests",
        ));
    }
    if keys != walk.required {
        return Err(fail(
            Kind::SupportMismatch,
            "support is not the requests' complete support",
        ));
    }
    Ok(())
}

fn basis_subject(basis: &Basis, subject: &Subject) -> Result<()> {
    subject_root(&basis.root, subject)
}

/// Check every cross-field rule of an artifact.
pub(super) fn artifact(value: &CollectionsArtifact) -> Result<()> {
    features(&value.features)?;
    match &value.body {
        ArtifactBody::Description(d) => description(d),
        ArtifactBody::Reading(r) => reading(&value.features, r),
        ArtifactBody::Candidate(c) => candidate(&value.features, c),
        ArtifactBody::Outcome(o) => match &o.status {
            super::model::OutcomeStatus::Refused { subject, .. } => {
                basis_subject(&o.basis, subject)
            }
            super::model::OutcomeStatus::Admitted(_) => Ok(()),
        },
    }
}

/// The leaves' complete support keys, as (sort key, record) pairs.
fn leaf_support(
    requests: &[Request],
    out: &mut std::collections::BTreeMap<(SupportKind, SubjectKey), SupportKey>,
) -> Result<()> {
    for request in requests {
        let place = match request {
            Request::Group(children) => {
                leaf_support(children, out)?;
                continue;
            }
            Request::Get(p) | Request::Add(p, _) | Request::Replace(p, _) | Request::Remove(p) => p,
        };
        let mut add = |kind, subject: SupportSubject| -> Result<()> {
            out.insert(support_key(kind, &subject)?, SupportKey { kind, subject });
            Ok(())
        };
        if let Some(owner) = place.collection.owner_place() {
            add(SupportKind::Owner, SupportSubject::Place(owner))?;
        }
        add(SupportKind::Slot, SupportSubject::Place(place.clone()))?;
        if matches!(request, Request::Add(..) | Request::Remove(_)) {
            add(
                SupportKind::Range,
                SupportSubject::Collection(place.collection.clone()),
            )?;
        }
        if matches!(request, Request::Remove(_)) {
            add(SupportKind::Children, SupportSubject::Place(place.clone()))?;
        }
    }
    Ok(())
}

/// The normalized mutations and the sorted support keys a candidate with
/// these requests must carry, by the same rules [`candidate`] checks.
///
/// Two exclusive requests on one place refuse as `DuplicateMutation`.
pub(super) fn candidate_closure(requests: &[Request]) -> Result<(Vec<Request>, Vec<SupportKey>)> {
    let mut walk = RequestWalk {
        nodes: 0,
        max_group_depth: 0,
        exclusive: Vec::new(),
        required: BTreeSet::new(),
        places: Vec::new(),
    };
    walk.visit(requests, 0)?;
    let mut exclusive = walk.exclusive;
    exclusive.sort_by(|a, b| a.0.cmp(&b.0));
    if exclusive.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(fail(
            Kind::DuplicateMutation,
            "two exclusive requests name one place",
        ));
    }
    let mutations = exclusive.into_iter().map(|(_, r)| r.clone()).collect();
    let mut support = std::collections::BTreeMap::new();
    leaf_support(requests, &mut support)?;
    Ok((mutations, support.into_values().collect()))
}

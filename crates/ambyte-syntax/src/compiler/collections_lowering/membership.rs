//! Fixed-basis membership planning. The compiler retains a complete proposal,
//! never applies it, and does not provide an admission or wire path.
//! The target must independently establish the snapshot and corroborate support.

mod proposal;

use super::traversal::{
    self, Entry, Mode, MAX_ENTRIES, MAX_FIELD, MAX_KEY, MAX_OWNER, MAX_PAYLOAD,
};
use super::{
    check_boundaries, collections_features_used, contract, digest_core_module, evaluate, field_of,
    leaves, owner_path, parse_sha256, point_request, requirement, validate_source, Basis,
    CanonicalValue, Collection, CollectionsArtifact, CollectionsContractHeader, CompilerContext,
    Contract, CoreExpr, CoreModule, CoreNode, CoreValue, Leaf, Limits, Operation, Place, Request,
    ResourceRef, SlotCandidateBinding, SlotLoweringErrorKind as K, SlotOp, Static, SupportFact,
    SupportKey, TypedValue, COLLECTIONS_LAWPACK,
};
use crate::canonical::encode_canonical_cbor;
use crate::collections_artifact::order::{support_key, SubjectKey};
use crate::collections_artifact::{
    FailureCode as F, Subject, SupportKind as S, SupportSubject as T,
};
use crate::core_ir::{CoreImportKind, CoreObstructionArm};
use std::collections::BTreeMap;

pub(super) const MANIFEST: &str =
    "sha256:09504d9d3752cb64c9544677868fa996421fb2f42b98fe2a4ff35d308edededb";
const MAX_MEMBERS: usize = 64;
const MAX_ACTIONS: usize = 64;

pub(super) fn uses_profile(core: &CoreModule) -> bool {
    core.imports.iter().any(|i| {
        i.kind == CoreImportKind::Lawpack
            && i.resource.coordinate == COLLECTIONS_LAWPACK
            && i.resource.digest.as_deref() == Some(MANIFEST)
    })
}

/// Complete canonical membership supplied by the observation adapter.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extent {
    /// The field beneath a stable owner path.
    pub collection: Collection,
    /// Final cardinality bound.
    pub capacity: u64,
    /// All members, sorted by canonical key.
    pub entries: Vec<Entry>,
}

/// The bounded basis world, including all nonempty owned collections.
/// Include explicit empty extents for each empty collection accessed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    /// Shared by all observations.
    pub basis: Basis,
    /// Absence of an extent cannot establish a missing slot.
    pub extents: Vec<Extent>,
}

/// An authored request, before normalization.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Witnessed slot request.
    Point(Box<Request>),
    /// Complete iteration over the indicated collection.
    Iter(Box<Collection>),
}

/// One result in authored read order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reading {
    /// Basis payload or established absence.
    Get(Option<Vec<u8>>),
    /// Complete basis entries.
    Iter(Vec<Entry>),
}

/// Net membership obligation. A payload replacement never changes cardinality.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Aggregate {
    /// A field with an add or removal.
    pub collection: Collection,
    /// Basis count.
    pub before: u64,
    /// Number of new members.
    pub added: u64,
    /// Number of departing members.
    pub removed: u64,
    /// Proposed count.
    pub after: u64,
    /// Bound checked against the proposed count.
    pub capacity: u64,
}

/// Compiler-only candidate. All references are to one operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// Digest-bound Core and intent.
    pub operation: Operation,
    /// Required capabilities of the entire program.
    pub requirement: CollectionsContractHeader,
    /// Common anchor.
    pub basis: Basis,
    /// Shared operation envelope.
    pub limits: Limits,
    /// Authored order, including repeat observations.
    pub requests: Vec<Action>,
    /// Results from the unchanged basis.
    pub readings: Vec<Reading>,
    /// Coalesced evidence obligations.
    pub support: Vec<SupportFact>,
    /// Exclusive writes in canonical place order.
    pub mutations: Vec<Request>,
    /// Final count obligations in canonical collection order.
    pub aggregates: Vec<Aggregate>,
    /// Authored operation handlers retained from the commit effect.
    pub commit_failures: BTreeMap<String, CoreObstructionArm>,
    /// Preparation cost, including repeated observations and normalization.
    pub work_used: u64,
}

/// Whole-operation diagnostic. The subject never changes where the failure belongs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    /// Enclosing Core intent.
    pub intent: String,
    /// Stable operation reason.
    pub code: F,
    /// Logical subject for diagnostics.
    pub subject: Subject,
    /// Preparation work actually spent.
    pub work_used: u64,
    /// Source or binding detail for failures before a valid proposal.
    pub source: Option<K>,
}

type Result<T> = std::result::Result<T, Box<Failure>>;

struct Builder<'a> {
    intent: &'a str,
    binding: &'a SlotCandidateBinding<'a>,
    snapshot: &'a Snapshot,
    work: u64,
    scans: u64,
    support: BTreeMap<(S, SubjectKey), SupportKey>,
    readings: Vec<Reading>,
}

impl Builder<'_> {
    fn failure(&self, code: F, subject: Subject) -> Box<Failure> {
        Box::new(Failure {
            intent: self.intent.into(),
            code,
            subject,
            work_used: self.work,
            source: None,
        })
    }

    fn invalid(&self, kind: K) -> Box<Failure> {
        let code = if kind == K::BasisMismatch {
            F::BasisMismatch
        } else {
            F::Unavailable
        };
        let mut f = self.failure(code, Subject::Operation);
        f.source = Some(kind);
        f
    }

    fn bound(&self) -> Box<Failure> {
        self.failure(F::ModelBound, Subject::Operation)
    }

    fn charge(&mut self) -> Result<()> {
        if self.work >= self.binding.limits.work {
            return Err(self.failure(F::WorkExhausted, Subject::Operation));
        }
        self.work += 1;
        Ok(())
    }

    fn observe(&mut self, kind: S, subject: T) -> Result<()> {
        self.charge()?;
        let key = support_key(kind, &subject).map_err(|_| self.invalid(K::InputMismatch))?;
        self.support.insert(key, SupportKey { kind, subject });
        Ok(())
    }

    fn action(&self, leaf: &Leaf, c: &Contract) -> Result<Action> {
        match leaf.op {
            SlotOp::Traverse(Mode::All) => {
                let CoreExpr::Const(CoreValue::String(field)) = field_of(&leaf.input, "field")
                else {
                    return Err(self.invalid(K::UnloweredPlace));
                };
                let Static::Value(path) =
                    evaluate(&field_of(&leaf.input, "owner"), self.binding.input)
                else {
                    return Err(self.invalid(K::InputMismatch));
                };
                let owner =
                    owner_path(self.intent, &path, c).map_err(|e| self.invalid(e.kind()))?;
                Ok(Action::Iter(Box::new(Collection {
                    namespace: c.namespace.clone(),
                    root: self.binding.basis.root.clone(),
                    owner,
                    field,
                })))
            }
            SlotOp::Traverse(_) | SlotOp::Commit => Err(self.invalid(K::SourceLaw)),
            _ => point_request(self.intent, leaf, self.binding, c)
                .map(|r| Action::Point(Box::new(r)))
                .map_err(|e| self.invalid(e.kind())),
        }
    }

    fn evaluate(&mut self, action: &Action, c: &Contract) -> Result<()> {
        self.charge()?;
        let collection = match action {
            Action::Iter(collection) => collection.as_ref(),
            Action::Point(r) => &self.target(r)?.collection,
        };
        if let Some(owner) = collection.owner_place() {
            self.observe(S::Owner, T::Place(owner.clone()))?;
            if self.snapshot.lookup(&owner).is_none() {
                return Err(self.failure(F::Unavailable, Subject::Place(owner)));
            }
        }
        let extent = self
            .snapshot
            .extent(collection)
            .ok_or_else(|| self.failure(F::Unavailable, Subject::Collection(collection.clone())))?;
        match action {
            Action::Point(r) => {
                let (_, keys) =
                    CollectionsArtifact::candidate_closure(std::slice::from_ref(r.as_ref()))
                        .map_err(|_| self.invalid(K::InputMismatch))?;
                for key in keys {
                    if key.kind != S::Owner {
                        self.observe(key.kind, key.subject)?;
                    }
                }
                if let Request::Get(p) = r.as_ref() {
                    let value = self.snapshot.lookup(p);
                    if value.is_some() {
                        self.charge()?;
                    }
                    self.readings.push(Reading::Get(value.cloned()));
                }
            }
            Action::Iter(_) => {
                self.observe(S::Range, T::Collection(collection.clone()))?;
                let mut entries = Vec::new();
                for entry in &extent.entries {
                    if self.scans >= self.binding.limits.scan {
                        return Err(
                            self.failure(F::Incomplete, Subject::Collection(collection.clone()))
                        );
                    }
                    self.charge()?;
                    self.scans += 1;
                    self.observe(
                        S::Slot,
                        T::Place(Place {
                            collection: collection.clone(),
                            key: TypedValue {
                                ty: c.ty("Key"),
                                value: CanonicalValue::Bytes(entry.key.clone()),
                            },
                        }),
                    )?;
                    if self.scans > self.binding.limits.results {
                        return Err(self.bound());
                    }
                    self.charge()?;
                    entries.push(entry.clone());
                }
                self.readings.push(Reading::Iter(entries));
            }
        }
        Ok(())
    }

    fn plan(mut self, context: &CompilerContext, core: &CoreModule) -> Result<Plan> {
        let intent = core
            .intents
            .get(self.intent)
            .ok_or_else(|| self.invalid(K::UnknownIntent))?;
        let c = contract(context).map_err(|e| self.invalid(e.kind()))?;
        if !uses_profile(core) || Some(c.digest) != parse_sha256(MANIFEST) {
            return Err(self.invalid(K::UnauthenticatedLawpack));
        }
        validate_source(context, core).map_err(|e| self.invalid(e.kind()))?;
        let leaves =
            leaves(context, self.intent, &intent.body).map_err(|e| self.invalid(e.kind()))?;
        check_boundaries(self.intent, &leaves, intent.basis.as_ref(), self.binding)
            .map_err(|e| self.invalid(e.kind()))?;
        let count = leaves.iter().filter(|l| l.op != SlotOp::Commit).count();
        if count == 0 {
            return Err(self.invalid(K::NoSlotOperation));
        }
        if count > MAX_ACTIONS || count as u64 > self.binding.limits.requests {
            return Err(self.bound());
        }
        let requests = leaves
            .iter()
            .filter(|l| l.op != SlotOp::Commit)
            .map(|l| self.action(l, &c))
            .collect::<Result<Vec<_>>>()?;
        self.preflight(&requests, &c)?;
        let commit_failures = intent
            .body
            .nodes
            .iter()
            .filter_map(|node| match node {
                CoreNode::Effect {
                    obstruction_map, ..
                } => Some(obstruction_map),
                _ => None,
            })
            .zip(&leaves)
            .find_map(|(map, leaf)| (leaf.op == SlotOp::Commit).then(|| map.clone()))
            .unwrap_or_default();
        let digest = digest_core_module(core).map_err(|_| self.invalid(K::SourceLaw))?;
        for request in &requests {
            self.evaluate(request, &c)?;
        }
        let mutations = self.normalize(&requests)?;
        let support = self
            .support
            .values()
            .map(|key| {
                traversal::fact(self.binding, key.kind, key.subject.clone())
                    .map_err(|e| self.invalid(e.kind()))
            })
            .collect::<Result<Vec<_>>>()?;
        let aggregates = self.aggregate(&mutations)?;
        Ok(Plan {
            operation: Operation {
                source_core: ResourceRef {
                    id: core.coordinate.clone(),
                    digest: *digest.bytes(),
                },
                intent: self.intent.into(),
            },
            requirement: requirement(c.digest, &collections_features_used(context, core)),
            basis: self.binding.basis.clone(),
            limits: self.binding.limits,
            requests,
            readings: self.readings,
            support,
            mutations,
            aggregates,
            commit_failures,
            work_used: self.work,
        })
    }
}

/// Prepare a complete membership proposal against one immutable observation.
///
/// # Errors
/// Refuses unsupported Core, unbound observations, exceeded bounds or an
/// inconsistent whole proposal. A successful plan still requires a consumer.
pub fn lower_membership(
    context: &CompilerContext,
    core: &CoreModule,
    intent: &str,
    binding: &SlotCandidateBinding<'_>,
    snapshot: &Snapshot,
) -> Result<Plan> {
    Builder {
        intent,
        binding,
        snapshot,
        work: 0,
        scans: 0,
        support: BTreeMap::new(),
        readings: Vec::new(),
    }
    .plan(context, core)
}

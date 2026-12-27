//! This module owns the Target IR checks and candidate lowering of slot operations
//! (ambyte-lang/ambyte#293).
//!
//! An intent whose Core body uses the `ambyte.collections@1` slot effects (#499)
//! lowers to one `ambyte.collections.artifact/v1` candidate for a concrete binding:
//! the intent's input value, the target's basis and limits, and the target's
//! support evidence. Lowering follows ruling W6 in
//! `docs/design/collections-wire-v1.md`:
//!
//! - the current lowering handles straight-line bodies only. That is a limit of
//!   this lowering, not a language law (owner rulings 2026-12-07, W6): a slot
//!   effect under a loop or branch refuses with the typed
//!   `SlotEffectUnderControl` before any value is read or the program runs, and
//!   an effect outside the collections lawpack refuses (`MixedEffects`);
//! - a place's field is a source literal, and its owner and key come from the
//!   intent input; anything else refuses (`UnloweredPlace`, `UnloweredValue`);
//! - requests keep authored order; mutations and support are the codec's own
//!   closure (ruling W2); work follows the reference preparation schedule;
//! - the requirement's features are derived from the whole lowered program,
//!   including unexecuted branches, and the candidate is admitted only through
//!   [`crate::collections_capability::admit_collections_package`].
//!
//! The compiler places evidence; it never verifies it. A candidate is data: the
//! target reconstructs and verifies everything against its own state.

pub mod membership;
pub mod traversal;

use std::fmt;

use crate::canonical::{digest_core_module, CanonicalValue};
use crate::collections_artifact::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsArtifactErrorKind,
    CollectionsFeature, Limits, Operation, OwnerComponent, Place, Request, ResourceRef,
    SupportFact, SupportKey, TypedValue, COLLECTIONS_ARTIFACT_API_VERSION,
    COLLECTIONS_SEMANTICS_ID,
};
use crate::collections_capability::{
    admit_collections_package, AdmittedCollectionsPackage, CollectionsCapabilityFailure,
    CollectionsContractHeader,
};
use crate::core_ir::{
    CoreBlock, CoreExpr, CoreModule, CoreNode, CoreValue, CORE_APPLICATION_INPUT_LOCAL_ID,
};
use std::collections::BTreeMap;

use super::collections_slot::{check_collections_slots, field_of, resolve, COLLECTIONS_LAWPACK};
use super::CompilerContext;

/// Stable reasons a slot operation does not lower to a candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotLoweringErrorKind {
    /// The module has no intent with that name.
    UnknownIntent,
    /// The intent breaks a source law that `compile_to_core` checks (#499).
    SourceLaw,
    /// The intent uses no slot effect.
    NoSlotOperation,
    /// A slot effect sits under a loop or branch, which the current lowering
    /// does not support (a limit of this lowering, not a language law).
    SlotEffectUnderControl,
    /// The intent performs an effect outside the collections lawpack.
    MixedEffects,
    /// The collections lawpack reference carries no SHA-256 digest.
    UnauthenticatedLawpack,
    /// A place is not a literal field with an owner and key from the input.
    UnloweredPlace,
    /// A written value is neither a literal nor taken from the input.
    UnloweredValue,
    /// The bound input does not supply a place's owner path, key or value.
    InputMismatch,
    /// The binding's basis evidence is not the value of the intent's authored basis.
    BasisMismatch,
    /// The intent guards its operation with `require` or `attempt`, which no
    /// candidate request can carry.
    UnloweredGuard,
    /// A slot effect follows the operation's `commit`, its candidate boundary.
    AfterCommit,
    /// A slot-only caller cannot represent traversal obligations.
    TraversalRequired,
    /// The membership profile must retain its candidate obligations.
    MembershipRequired,
    /// A request, result, owner, scan or work limit would be exceeded.
    TraversalBound,
    /// The target did not supply a complete range reading.
    IncompleteTraversal,
    /// The target has no observation authority.
    UnavailableTraversal,
    /// The membership, payloads or their support are inconsistent.
    InvalidTraversalEvidence,
    /// The candidate breaks the artifact contract.
    Artifact(CollectionsArtifactErrorKind),
}

/// A refused lowering. Nothing was emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotLoweringError {
    kind: SlotLoweringErrorKind,
    detail: String,
}

impl SlotLoweringError {
    fn new(kind: SlotLoweringErrorKind, detail: impl Into<String>) -> Self {
        Self {
            kind,
            detail: detail.into(),
        }
    }

    /// The stable refusal kind.
    #[must_use]
    pub const fn kind(&self) -> SlotLoweringErrorKind {
        self.kind
    }
}

impl fmt::Display for SlotLoweringError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)
    }
}

impl std::error::Error for SlotLoweringError {}

impl fmt::Debug for SlotCandidateBinding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SlotCandidateBinding")
            .field("basis", &self.basis)
            .field("limits", &self.limits)
            .field("input", &self.input)
            .finish_non_exhaustive()
    }
}

impl From<crate::collections_artifact::CollectionsArtifactError> for SlotLoweringError {
    fn from(error: crate::collections_artifact::CollectionsArtifactError) -> Self {
        Self::new(
            SlotLoweringErrorKind::Artifact(error.kind()),
            error.to_string(),
        )
    }
}

/// What the target supplies to lower one operation.
pub struct SlotCandidateBinding<'a> {
    /// The basis the operation observes; its root is every place's root.
    pub basis: Basis,
    /// The operation limits the target verified.
    pub limits: Limits,
    /// The intent's input record: a map from field name to value. An owner is an
    /// array of `{field: text, key: bytes}` maps; keys and payloads are bytes.
    pub input: &'a CanonicalValue,
    /// Target-typed evidence for each support key. The compiler places it and
    /// never inspects it.
    pub evidence: &'a dyn Fn(&SupportKey) -> TypedValue,
}

/// A lowered candidate and the requirement derived from its program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoweredSlotCandidate {
    requirement: CollectionsContractHeader,
    artifact: CollectionsArtifact,
}

impl LoweredSlotCandidate {
    /// The package requirement: features derived from the lowered program.
    #[must_use]
    pub const fn requirement(&self) -> &CollectionsContractHeader {
        &self.requirement
    }

    /// The candidate artifact. The compiler's emission path goes through
    /// [`Self::admit`]; this accessor and the public encoder do not enforce it.
    #[must_use]
    pub const fn artifact(&self) -> &CollectionsArtifact {
        &self.artifact
    }

    /// Admit the candidate for a target, or refuse before anything is emitted.
    ///
    /// `offer` is the target's collections offer, or `None` when it has none.
    ///
    /// # Errors
    ///
    /// The capability refusal, as `admit_collections_package` reports it.
    pub fn admit(
        &self,
        offer: Option<&CollectionsContractHeader>,
    ) -> Result<AdmittedCollectionsPackage, CollectionsCapabilityFailure> {
        admit_collections_package(
            &self.requirement,
            std::slice::from_ref(&self.artifact),
            offer,
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SlotOp {
    Traverse(traversal::Mode),
    Get,
    Add,
    Replace,
    Remove,
    Commit,
}

fn slot_op(context: &CompilerContext, effect: &str) -> Option<SlotOp> {
    let signature = context.effect_signatures.get(effect)?;
    if signature.lawpack.coordinate != COLLECTIONS_LAWPACK {
        return None;
    }
    match signature
        .coordinate
        .strip_prefix(COLLECTIONS_LAWPACK)?
        .strip_prefix('.')?
    {
        "iter" => Some(SlotOp::Traverse(traversal::Mode::All)),
        "iterEqual" => Some(SlotOp::Traverse(traversal::Mode::Equal)),
        "removeEqual" => Some(SlotOp::Traverse(traversal::Mode::RemoveEqual)),
        "get" => Some(SlotOp::Get),
        "add" => Some(SlotOp::Add),
        "replace" => Some(SlotOp::Replace),
        "remove" => Some(SlotOp::Remove),
        "commit" => Some(SlotOp::Commit),
        _ => None,
    }
}

fn block_uses(
    context: &CompilerContext,
    block: &CoreBlock,
    matches_op: fn(SlotOp) -> bool,
) -> bool {
    block.nodes.iter().any(|node| match node {
        CoreNode::Effect { effect, .. } => slot_op(context, effect).is_some_and(matches_op),
        CoreNode::For { body, .. } => block_uses(context, body, matches_op),
        CoreNode::Branch {
            then_block,
            else_block,
            ..
        } => {
            block_uses(context, then_block, matches_op)
                || block_uses(context, else_block, matches_op)
        }
        CoreNode::Let { .. }
        | CoreNode::Require { .. }
        | CoreNode::Attempt { .. }
        | CoreNode::ExternalActionRequest { .. } => false,
    })
}

fn block_uses_slot(context: &CompilerContext, block: &CoreBlock) -> bool {
    block_uses(context, block, |_| true)
}

fn block_has_guard(block: &CoreBlock) -> bool {
    block.nodes.iter().any(|node| match node {
        CoreNode::Require { .. } | CoreNode::Attempt { .. } => true,
        CoreNode::For { body, .. } => block_has_guard(body),
        CoreNode::Branch {
            then_block,
            else_block,
            ..
        } => block_has_guard(then_block) || block_has_guard(else_block),
        CoreNode::Let { .. } | CoreNode::Effect { .. } | CoreNode::ExternalActionRequest { .. } => {
            false
        }
    })
}

fn block_has_effect(block: &CoreBlock) -> bool {
    block.nodes.iter().any(|node| match node {
        CoreNode::Effect { .. } | CoreNode::ExternalActionRequest { .. } => true,
        CoreNode::For { body, .. } => block_has_effect(body),
        CoreNode::Branch {
            then_block,
            else_block,
            ..
        } => block_has_effect(then_block) || block_has_effect(else_block),
        CoreNode::Let { .. } | CoreNode::Require { .. } | CoreNode::Attempt { .. } => false,
    })
}

/// The collection features the whole lowered program uses, in canonical order.
///
/// Every intent counts, including effects under loops and unexecuted branches.
/// Traversal always implies the slot prerequisite.
#[must_use]
pub fn collections_features_used(
    context: &CompilerContext,
    core: &CoreModule,
) -> Vec<CollectionsFeature> {
    let mut features = Vec::new();
    if core
        .intents
        .values()
        .any(|intent| block_uses_slot(context, &intent.body))
    {
        if membership::uses_profile(core) {
            features.push(CollectionsFeature::Membership);
        }
        features.push(CollectionsFeature::Slot);
        if core
            .intents
            .values()
            .any(|i| block_uses(context, &i.body, |op| matches!(op, SlotOp::Traverse(_))))
        {
            features.push(CollectionsFeature::Traversal);
        }
    }
    features
}

/// One authored slot effect with its let-resolved input.
struct Leaf {
    op: SlotOp,
    input: CoreExpr,
}

fn leaves(
    context: &CompilerContext,
    intent: &str,
    body: &CoreBlock,
) -> Result<Vec<Leaf>, SlotLoweringError> {
    use SlotLoweringErrorKind as K;
    let mut lets: BTreeMap<&str, &CoreExpr> = BTreeMap::new();
    for node in &body.nodes {
        if let CoreNode::Let { binding, value } = node {
            lets.insert(binding.id.as_str(), value);
        }
    }
    let mut out = Vec::new();
    for node in &body.nodes {
        match node {
            CoreNode::Effect { effect, input, .. } => {
                let op = slot_op(context, effect).ok_or_else(|| {
                    SlotLoweringError::new(
                        K::MixedEffects,
                        format!(
                            "intent `{intent}` performs `{effect}` outside {COLLECTIONS_LAWPACK}"
                        ),
                    )
                })?;
                let input = resolve(input, &lets, 0).ok_or_else(|| {
                    SlotLoweringError::new(
                        K::UnloweredPlace,
                        format!("intent `{intent}`: the input of `{effect}` does not resolve"),
                    )
                })?;
                out.push(Leaf { op, input });
            }
            CoreNode::For { body, .. } if block_uses_slot(context, body) => {
                return Err(control(intent));
            }
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } if block_uses_slot(context, then_block) || block_uses_slot(context, else_block) => {
                return Err(control(intent));
            }
            CoreNode::For { body, .. } if block_has_guard(body) => return Err(guard(intent)),
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } if block_has_guard(then_block) || block_has_guard(else_block) => {
                return Err(guard(intent));
            }
            CoreNode::For { body, .. } if block_has_effect(body) => {
                return Err(mixed(intent));
            }
            CoreNode::Branch {
                then_block,
                else_block,
                ..
            } if block_has_effect(then_block) || block_has_effect(else_block) => {
                return Err(mixed(intent));
            }
            CoreNode::ExternalActionRequest { .. } => return Err(mixed(intent)),
            CoreNode::Require { .. } | CoreNode::Attempt { .. } => return Err(guard(intent)),
            CoreNode::Let { .. } | CoreNode::For { .. } | CoreNode::Branch { .. } => {}
        }
    }
    Ok(out)
}

fn control(intent: &str) -> SlotLoweringError {
    SlotLoweringError::new(
        SlotLoweringErrorKind::SlotEffectUnderControl,
        format!(
            "intent `{intent}` performs a slot effect under a loop or branch, which the current lowering does not support (it lowers straight-line bodies only)"
        ),
    )
}

fn guard(intent: &str) -> SlotLoweringError {
    SlotLoweringError::new(
        SlotLoweringErrorKind::UnloweredGuard,
        format!("intent `{intent}` guards its slot operation, which a candidate cannot carry"),
    )
}

fn mixed(intent: &str) -> SlotLoweringError {
    SlotLoweringError::new(
        SlotLoweringErrorKind::MixedEffects,
        format!("intent `{intent}` performs an effect outside {COLLECTIONS_LAWPACK}"),
    )
}

fn input_field<'v>(value: &'v CanonicalValue, name: &str) -> Option<&'v CanonicalValue> {
    let CanonicalValue::Map(entries) = value else {
        return None;
    };
    entries.iter().find_map(|(key, value)| match key {
        CanonicalValue::Text(key) if key == name => Some(value),
        _ => None,
    })
}

/// A place component or written value, evaluated against the bound input.
enum Static {
    /// A literal, or an input path the input supplies.
    Value(CanonicalValue),
    /// An input path the input does not supply.
    Missing,
    /// Any other expression: it has no static value.
    Computed,
}

fn evaluate(expr: &CoreExpr, input: &CanonicalValue) -> Static {
    match expr {
        CoreExpr::Const(CoreValue::Bytes(bytes)) => {
            Static::Value(CanonicalValue::Bytes(bytes.clone()))
        }
        CoreExpr::Const(CoreValue::String(text)) => {
            Static::Value(CanonicalValue::Text(text.clone()))
        }
        CoreExpr::Local { reference } if reference.id == CORE_APPLICATION_INPUT_LOCAL_ID => {
            Static::Value(input.clone())
        }
        CoreExpr::Field { base, field } => match evaluate(base, input) {
            Static::Value(base) => input_field(&base, field)
                .cloned()
                .map_or(Static::Missing, Static::Value),
            other => other,
        },
        _ => Static::Computed,
    }
}

struct Contract {
    digest: [u8; 32],
    namespace: ResourceRef,
}

impl Contract {
    fn ty(&self, name: &str) -> ResourceRef {
        ResourceRef {
            id: format!("{COLLECTIONS_LAWPACK}.{name}"),
            digest: self.digest,
        }
    }
}

fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    let hex = text.strip_prefix("sha256:")?;
    if hex.len() != 64 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    let mut out = [0; 32];
    for (index, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn contract(context: &CompilerContext) -> Result<Contract, SlotLoweringError> {
    let digest = context
        .effect_signatures
        .values()
        .find(|signature| signature.lawpack.coordinate == COLLECTIONS_LAWPACK)
        .and_then(|signature| signature.lawpack.digest.as_deref())
        .and_then(parse_sha256)
        .ok_or_else(|| {
            SlotLoweringError::new(
                SlotLoweringErrorKind::UnauthenticatedLawpack,
                format!("{COLLECTIONS_LAWPACK} has no SHA-256 digest"),
            )
        })?;
    Ok(Contract {
        digest,
        namespace: ResourceRef {
            id: COLLECTIONS_LAWPACK.to_owned(),
            digest,
        },
    })
}

fn mismatch(intent: &str, what: &str) -> SlotLoweringError {
    SlotLoweringError::new(
        SlotLoweringErrorKind::InputMismatch,
        format!("intent `{intent}`: the input does not bind {what}"),
    )
}

fn owner_path(
    intent: &str,
    value: &CanonicalValue,
    contract: &Contract,
) -> Result<Vec<OwnerComponent>, SlotLoweringError> {
    let CanonicalValue::Array(components) = value else {
        return Err(mismatch(intent, "an owner path"));
    };
    components
        .iter()
        .map(|component| {
            // An owner component is exactly a field and key. Projecting these
            // out of a larger record would silently discard structural data.
            if !matches!(component, CanonicalValue::Map(fields) if fields.len()==2) {
                return Err(mismatch(intent, "an owner component"));
            }
            match (
                input_field(component, "field"),
                input_field(component, "key"),
            ) {
                (Some(CanonicalValue::Text(field)), Some(key @ CanonicalValue::Bytes(_))) => {
                    Ok(OwnerComponent {
                        field: field.clone(),
                        key: TypedValue {
                            ty: contract.ty("Key"),
                            value: key.clone(),
                        },
                    })
                }
                _ => Err(mismatch(intent, "an owner component")),
            }
        })
        .collect()
}

fn place(
    intent: &str,
    expr: &CoreExpr,
    binding: &SlotCandidateBinding<'_>,
    contract: &Contract,
) -> Result<Place, SlotLoweringError> {
    let unlowered = || {
        SlotLoweringError::new(
            SlotLoweringErrorKind::UnloweredPlace,
            format!("intent `{intent}`: a place is not a literal field with an owner and key from the input"),
        )
    };
    let CoreExpr::Const(CoreValue::String(field)) = field_of(expr, "field") else {
        return Err(unlowered());
    };
    let owner = match evaluate(&field_of(expr, "owner"), binding.input) {
        Static::Value(owner) => owner,
        Static::Missing => return Err(mismatch(intent, "an owner")),
        Static::Computed => return Err(unlowered()),
    };
    let key = match evaluate(&field_of(expr, "key"), binding.input) {
        Static::Value(key @ CanonicalValue::Bytes(_)) => key,
        Static::Value(_) | Static::Missing => return Err(mismatch(intent, "a key")),
        Static::Computed => return Err(unlowered()),
    };
    Ok(Place {
        collection: Collection {
            namespace: contract.namespace.clone(),
            root: binding.basis.root.clone(),
            owner: owner_path(intent, &owner, contract)?,
            field,
        },
        key: TypedValue {
            ty: contract.ty("Key"),
            value: key,
        },
    })
}

fn payload(
    intent: &str,
    input: &CoreExpr,
    binding: &SlotCandidateBinding<'_>,
    contract: &Contract,
) -> Result<TypedValue, SlotLoweringError> {
    match evaluate(&field_of(input, "value"), binding.input) {
        Static::Computed => Err(SlotLoweringError::new(
            SlotLoweringErrorKind::UnloweredValue,
            format!("intent `{intent}`: a written value is neither a literal nor an input field"),
        )),
        Static::Value(value @ CanonicalValue::Bytes(_)) => Ok(TypedValue {
            ty: contract.ty("Payload"),
            value,
        }),
        Static::Value(_) | Static::Missing => Err(mismatch(intent, "a payload")),
    }
}

fn point_request(
    intent: &str,
    leaf: &Leaf,
    binding: &SlotCandidateBinding<'_>,
    contract: &Contract,
) -> Result<Request, SlotLoweringError> {
    use SlotLoweringErrorKind as K;
    let input = &leaf.input;
    let request = match leaf.op {
        SlotOp::Traverse(_) => {
            return Err(SlotLoweringError::new(
                K::TraversalRequired,
                "use traversal lowering for a scan",
            ))
        }
        SlotOp::Commit => {
            return Err(SlotLoweringError::new(
                K::SourceLaw,
                "commit is not a point request",
            ))
        }
        SlotOp::Get => Request::Get(place(intent, input, binding, contract)?),
        SlotOp::Remove => {
            Request::Remove(place(intent, &field_of(input, "place"), binding, contract)?)
        }
        SlotOp::Add | SlotOp::Replace => {
            let target = place(intent, &field_of(input, "place"), binding, contract)?;
            let value = payload(intent, input, binding, contract)?;
            if leaf.op == SlotOp::Add {
                Request::Add(target, value)
            } else {
                Request::Replace(target, value)
            }
        }
    };
    Ok(request)
}

/// Reference preparation work of one leaf: the visit, each support observation
/// (repeats included) and, for a mutation, its normalization.
fn leaf_work(request: &Request) -> u64 {
    let (place, exclusive, range, children) = match request {
        Request::Get(p) => (p, false, false, false),
        Request::Replace(p, _) => (p, true, false, false),
        Request::Add(p, _) => (p, true, true, false),
        Request::Remove(p) => (p, true, true, true),
        Request::Group(children) => return 1 + children.iter().map(leaf_work).sum::<u64>(),
    };
    let owner = !place.collection.owner.is_empty();
    1 + 1 + u64::from(owner) + u64::from(range) + u64::from(children) + u64::from(exclusive)
}

fn requirement(digest: [u8; 32], features: &[CollectionsFeature]) -> CollectionsContractHeader {
    CollectionsContractHeader {
        api_version: COLLECTIONS_ARTIFACT_API_VERSION.to_owned(),
        semantics_id: COLLECTIONS_SEMANTICS_ID.to_owned(),
        semantics_digest: digest.to_vec(),
        features: features
            .iter()
            .map(|feature| match feature {
                CollectionsFeature::Content => "content",
                CollectionsFeature::Membership => "membership",
                CollectionsFeature::Slot => "slot",
                CollectionsFeature::Traversal => "traversal",
            })
            .map(str::to_owned)
            .collect(),
    }
}

/// Refuse a slot effect after `commit` and a basis other than the authored one.
fn check_boundaries(
    intent: &str,
    leaves: &[Leaf],
    authored_basis: Option<&CoreExpr>,
    binding: &SlotCandidateBinding<'_>,
) -> Result<(), SlotLoweringError> {
    use SlotLoweringErrorKind as K;
    if let Some(commit) = leaves.iter().position(|leaf| leaf.op == SlotOp::Commit) {
        if leaves.len() > commit + 1 {
            return Err(SlotLoweringError::new(
                K::AfterCommit,
                format!("intent `{intent}` performs a slot effect after its `commit`"),
            ));
        }
    }
    {
        match authored_basis.map(|expr| evaluate(expr, binding.input)) {
            Some(Static::Value(value)) if value == binding.basis.evidence.value => {}
            _ => {
                return Err(SlotLoweringError::new(
                    K::BasisMismatch,
                    format!("intent `{intent}`: the bound basis is not the authored basis"),
                ))
            }
        }
    }
    Ok(())
}

fn validate_source(context: &CompilerContext, core: &CoreModule) -> Result<(), SlotLoweringError> {
    use SlotLoweringErrorKind as K;
    if let Err(errors) = check_collections_slots(context, core) {
        let detail = errors
            .first()
            .map_or_else(String::new, |error| error.message.clone());
        return Err(SlotLoweringError::new(K::SourceLaw, detail));
    }
    Ok(())
}

/// Lower one intent's slot operation to a candidate for a concrete binding.
///
/// # Errors
///
/// Refuses, before anything is emitted, an unknown intent, a source-law
/// violation, a body the current lowering does not support (a slot effect under a loop or
/// branch, which is a limit of this lowering, not a language law), a place or value
/// that is not static, an input that does not bind it, and a candidate that
/// breaks the artifact contract (including two mutations of one bound place).
pub fn lower_slot_candidate(
    context: &CompilerContext,
    core: &CoreModule,
    intent: &str,
    binding: &SlotCandidateBinding<'_>,
) -> Result<LoweredSlotCandidate, SlotLoweringError> {
    use SlotLoweringErrorKind as K;
    let Some((body, authored_basis)) = core
        .intents
        .get(intent)
        .map(|i| (&i.body, i.basis.as_ref()))
    else {
        return Err(SlotLoweringError::new(
            K::UnknownIntent,
            format!("no intent `{intent}`"),
        ));
    };
    validate_source(context, core)?;
    let leaves = leaves(context, intent, body)?;
    if leaves.iter().all(|leaf| leaf.op == SlotOp::Commit) {
        return Err(SlotLoweringError::new(
            K::NoSlotOperation,
            format!("intent `{intent}` uses no slot effect"),
        ));
    }
    check_boundaries(intent, &leaves, authored_basis, binding)?;
    let contract = contract(context)?;

    if membership::uses_profile(core) || Some(contract.digest) == parse_sha256(membership::MANIFEST)
    {
        return Err(SlotLoweringError::new(
            K::MembershipRequired,
            "use membership lowering for this profile",
        ));
    }
    let requests = leaves
        .iter()
        .filter(|leaf| leaf.op != SlotOp::Commit)
        .map(|leaf| point_request(intent, leaf, binding, &contract))
        .collect::<Result<Vec<_>, _>>()?;

    let (mutations, keys) = CollectionsArtifact::candidate_closure(&requests)?;
    let support = keys
        .into_iter()
        .map(|key| SupportFact {
            evidence: (binding.evidence)(&key),
            kind: key.kind,
            subject: key.subject,
        })
        .collect();
    let work_used = requests.iter().map(leaf_work).sum();
    let source_core = digest_core_module(core).map_err(|error| {
        SlotLoweringError::new(
            K::Artifact(CollectionsArtifactErrorKind::Canonical(error.kind())),
            error.to_string(),
        )
    })?;
    let features = collections_features_used(context, core);
    let artifact = CollectionsArtifact {
        semantics_digest: contract.digest,
        features,
        body: ArtifactBody::Candidate(Candidate {
            operation: Operation {
                source_core: ResourceRef {
                    id: core.coordinate.clone(),
                    digest: *source_core.bytes(),
                },
                intent: intent.to_owned(),
            },
            basis: binding.basis.clone(),
            limits: binding.limits,
            requests,
            support,
            mutations,
            work_used,
        }),
    };
    artifact.encode()?;
    Ok(LoweredSlotCandidate {
        requirement: requirement(contract.digest, &artifact.features),
        artifact,
    })
}

#[cfg(test)]
mod tests {
    use super::{leaf_work, parse_sha256};
    use crate::canonical::CanonicalValue;
    use crate::collections_artifact::{
        Collection, Place, Request, ResourceRef, RootOccurrence, TypedValue,
    };

    fn root_place() -> Place {
        let r = ResourceRef {
            id: "r".to_owned(),
            digest: [0; 32],
        };
        Place {
            collection: Collection {
                namespace: r.clone(),
                root: RootOccurrence {
                    target_profile: r.clone(),
                    world: vec![1],
                    root: vec![1],
                },
                owner: vec![],
                field: "f".to_owned(),
            },
            key: TypedValue {
                ty: r,
                value: CanonicalValue::Bytes(vec![1]),
            },
        }
    }

    #[test]
    fn an_add_to_a_root_collection_costs_four_preparation_units() {
        // Oracle: collections-reference-v1 § Reference work units, "preparation
        // costs four units: request, slot observation, range observation, and
        // normalization".
        let add = Request::Add(root_place(), root_place().key);
        assert_eq!(leaf_work(&add), 4);
    }

    #[test]
    fn a_digest_is_canonical_lowercase_hex_only() {
        assert!(parse_sha256(&format!("sha256:+f{}", "0".repeat(62))).is_none());
        assert!(parse_sha256(&format!("sha256:{}", "AB".repeat(32))).is_none());
    }

    #[test]
    fn a_digest_must_be_sha256_with_64_hex_digits() {
        assert!(parse_sha256("sha256:00").is_none());
        assert!(parse_sha256(&format!("sha1:{}", "0".repeat(64))).is_none());
        assert_eq!(
            parse_sha256(&format!("sha256:{}", "ab".repeat(32))),
            Some([0xab; 32])
        );
    }
}

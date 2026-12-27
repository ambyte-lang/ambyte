//! Semantic value identity, typed immutable links and ensure candidates.
//!
//! The contract is `docs/design/semantic-value-identity-v1.md` (#291). A
//! [`SemanticDigest`] is target-independent; it is never a target storage ID
//! such as Echo's `ContentAddressV1`, which [`TargetContentRef`] carries as a
//! separate type with no conversion. Normalizing an [`EnsureCandidate`]
//! coalesces equal ensures into one obligation while keeping every occurrence
//! and every unit of work charged; [`lower_ensures`] emits each obligation once
//! and only for a target that advertises [`VALUE_IDENTITY_CAPABILITY`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::rc::Rc;

use crate::canonical::{
    decode_canonical_cbor, digest_canonical_value, encode_canonical_cbor, CanonicalError,
    CanonicalValue,
};

/// Digest domain, including the version, of a semantic value.
pub const VALUE_IDENTITY_DOMAIN: &str = "ambyte.value-identity/v1";
/// Encoding name bound into every semantic value.
pub const VALUE_IDENTITY_ENCODING: &str = "edict.canonical-cbor/v1";
/// Semantic capability a target must advertise before ensures are lowered.
pub const VALUE_IDENTITY_CAPABILITY: &str = "ambyte.value-identity/v1";
/// Maximum typed links in one value (Echo's outgoing-edge ceiling).
pub const MAX_LINKS_PER_VALUE: usize = 16;
/// Maximum stored bytes of one value (Echo's atom ceiling).
pub const MAX_STORED_BYTES: usize = 1_048_576;
/// Maximum ensure requests in one candidate.
pub const MAX_REQUESTS: usize = 64;

/// Bytes covered by one unit of a size-metered compiler pass.
pub const BYTES_PER_WORK_UNIT: u64 = 1024;

/// Which declared resource ceiling a refusal names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ceiling {
    /// Distinct nodes visited across all roots of one candidate's closure.
    ClosureNodes,
    /// Longest active link path of one closure.
    ClosureDepth,
}

/// Declared resource ceilings a target may enforce.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ResourceCeilings {
    closure_nodes: Option<usize>,
    closure_depth: Option<usize>,
}

impl ResourceCeilings {
    /// No declared ceiling; only the work limit bounds a candidate.
    #[must_use]
    pub const fn unbounded() -> Self {
        Self {
            closure_nodes: None,
            closure_depth: None,
        }
    }

    /// Declare the most distinct nodes one candidate's closure may visit.
    #[must_use]
    pub const fn with_closure_nodes(mut self, limit: usize) -> Self {
        self.closure_nodes = Some(limit);
        self
    }

    /// Declare the longest active link path one closure may take.
    #[must_use]
    pub const fn with_closure_depth(mut self, limit: usize) -> Self {
        self.closure_depth = Some(limit);
        self
    }

    /// Declared node ceiling, if any.
    #[must_use]
    pub const fn closure_nodes(&self) -> Option<usize> {
        self.closure_nodes
    }

    /// Declared depth ceiling, if any.
    #[must_use]
    pub const fn closure_depth(&self) -> Option<usize> {
        self.closure_depth
    }
}

/// Target-independent SHA-256 identity of a semantic value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemanticDigest([u8; 32]);

impl SemanticDigest {
    /// Wrap raw digest bytes, for example a digest claimed by imported content.
    #[must_use]
    pub const fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// Return the raw digest bytes.
    #[must_use]
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

impl fmt::Display for SemanticDigest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sha256:")?;
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

/// A target's own storage identity for content, such as Echo's
/// `ContentAddressV1`. It is deliberately not convertible to or from a
/// [`SemanticDigest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetContentRef {
    /// Target profile that derived the storage ID.
    pub target_profile: String,
    /// Opaque storage identity within that target.
    pub storage_id: [u8; 32],
}

/// Why a value or stored form was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    /// The type identity is empty.
    EmptyType,
    /// The value has more than [`MAX_LINKS_PER_VALUE`] links.
    TooManyLinks,
    /// The stored form exceeds [`MAX_STORED_BYTES`].
    TooLarge,
    /// The stored form is not the canonical four-element shape.
    Malformed(String),
    /// The value cannot be canonically encoded.
    Canonical(CanonicalError),
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyType => f.write_str("semantic value type is empty"),
            Self::TooManyLinks => write!(f, "more than {MAX_LINKS_PER_VALUE} links"),
            Self::TooLarge => write!(f, "stored form exceeds {MAX_STORED_BYTES} bytes"),
            Self::Malformed(reason) => write!(f, "malformed semantic value: {reason}"),
            Self::Canonical(error) => write!(f, "canonical encoding: {error}"),
        }
    }
}

impl std::error::Error for ValueError {}

impl From<CanonicalError> for ValueError {
    fn from(error: CanonicalError) -> Self {
        Self::Canonical(error)
    }
}

/// A typed immutable link: the digest of the target and the type expected there.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TypedLink {
    expected_type: String,
    target: SemanticDigest,
}

impl TypedLink {
    /// Create a link.
    ///
    /// # Errors
    ///
    /// Returns [`ValueError::EmptyType`] for an empty expected type.
    pub fn new(expected_type: &str, target: SemanticDigest) -> Result<Self, ValueError> {
        if expected_type.is_empty() {
            return Err(ValueError::EmptyType);
        }
        Ok(Self {
            expected_type: expected_type.to_owned(),
            target,
        })
    }

    /// Return the expected type.
    #[must_use]
    pub fn expected_type(&self) -> &str {
        &self.expected_type
    }

    /// Return the target digest.
    #[must_use]
    pub const fn target(&self) -> SemanticDigest {
        self.target
    }
}

/// An authored immutable value: type identity, canonical payload and links.
///
/// Mutable names inside the payload are inert data; nothing here reads them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemanticValue {
    type_name: String,
    payload: CanonicalValue,
    links: Vec<TypedLink>,
}

impl SemanticValue {
    /// Create a value.
    ///
    /// # Errors
    ///
    /// Refuses an empty type or more than [`MAX_LINKS_PER_VALUE`] links.
    pub fn new(
        type_name: &str,
        payload: CanonicalValue,
        links: Vec<TypedLink>,
    ) -> Result<Self, ValueError> {
        if type_name.is_empty() {
            return Err(ValueError::EmptyType);
        }
        if links.len() > MAX_LINKS_PER_VALUE {
            return Err(ValueError::TooManyLinks);
        }
        Ok(Self {
            type_name: type_name.to_owned(),
            payload,
            links,
        })
    }

    /// Return the type identity.
    #[must_use]
    pub fn type_name(&self) -> &str {
        &self.type_name
    }

    /// Return the payload.
    #[must_use]
    pub const fn payload(&self) -> &CanonicalValue {
        &self.payload
    }

    /// Return the links in authored order.
    #[must_use]
    pub fn links(&self) -> &[TypedLink] {
        &self.links
    }

    fn canonical_value(&self) -> CanonicalValue {
        CanonicalValue::Array(vec![
            CanonicalValue::Text(VALUE_IDENTITY_ENCODING.to_owned()),
            CanonicalValue::Text(self.type_name.clone()),
            self.payload.clone(),
            CanonicalValue::Array(
                self.links
                    .iter()
                    .map(|link| {
                        CanonicalValue::Array(vec![
                            CanonicalValue::Text(link.expected_type.clone()),
                            CanonicalValue::Bytes(link.target.0.to_vec()),
                        ])
                    })
                    .collect(),
            ),
        ])
    }

    /// Return the stored form: canonical CBOR of the four-element value.
    ///
    /// # Errors
    ///
    /// Refuses a payload that cannot be canonically encoded or a stored form
    /// over [`MAX_STORED_BYTES`].
    pub fn stored_bytes(&self) -> Result<Vec<u8>, ValueError> {
        let bytes = encode_canonical_cbor(&self.canonical_value())?;
        if bytes.len() > MAX_STORED_BYTES {
            return Err(ValueError::TooLarge);
        }
        Ok(bytes)
    }

    /// Return the semantic digest under [`VALUE_IDENTITY_DOMAIN`].
    ///
    /// # Errors
    ///
    /// Refuses a payload that cannot be canonically encoded.
    pub fn digest(&self) -> Result<SemanticDigest, ValueError> {
        Ok(SemanticDigest(digest_canonical_value(
            VALUE_IDENTITY_DOMAIN,
            &self.canonical_value(),
        )?))
    }

    /// Decode a stored form.
    ///
    /// # Errors
    ///
    /// Refuses oversized, non-canonical or wrongly shaped bytes, and any
    /// encoding name other than [`VALUE_IDENTITY_ENCODING`].
    pub fn decode(bytes: &[u8]) -> Result<Self, ValueError> {
        if bytes.len() > MAX_STORED_BYTES {
            return Err(ValueError::TooLarge);
        }
        let decoded = decode_canonical_cbor(bytes)
            .map_err(|error| ValueError::Malformed(error.to_string()))?;
        let malformed = |reason: &str| ValueError::Malformed(reason.to_owned());
        let CanonicalValue::Array(parts) = decoded else {
            return Err(malformed("not an array"));
        };
        let [encoding, type_name, payload, links] = <[CanonicalValue; 4]>::try_from(parts)
            .map_err(|_| malformed("not a four-element array"))?;
        if encoding != CanonicalValue::Text(VALUE_IDENTITY_ENCODING.to_owned()) {
            return Err(malformed("unsupported encoding"));
        }
        let CanonicalValue::Text(type_name) = type_name else {
            return Err(malformed("type is not text"));
        };
        let CanonicalValue::Array(links) = links else {
            return Err(malformed("links are not an array"));
        };
        let links = links
            .into_iter()
            .map(|link| {
                let CanonicalValue::Array(pair) = link else {
                    return Err(malformed("link is not an array"));
                };
                let [expected, target] = <[CanonicalValue; 2]>::try_from(pair)
                    .map_err(|_| malformed("link is not a pair"))?;
                let (CanonicalValue::Text(expected), CanonicalValue::Bytes(target)) =
                    (expected, target)
                else {
                    return Err(malformed("link has the wrong member types"));
                };
                let target = <[u8; 32]>::try_from(target)
                    .map_err(|_| malformed("link digest is not 32 bytes"))?;
                TypedLink::new(&expected, SemanticDigest(target))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(&type_name, payload, links)
    }
}

/// Why a stored form is malformed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MalformedReason {
    /// The bytes do not decode to a semantic value of this version.
    Decode,
    /// The bytes decode but re-digest to a different digest.
    DigestMismatch,
}

/// Content available to a candidate or a reader, keyed by claimed digest.
#[derive(Debug, Clone, Default)]
pub struct ContentBasis {
    entries: BTreeMap<SemanticDigest, Vec<u8>>,
}

impl ContentBasis {
    /// Create an empty basis.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Make stored bytes available under a claimed digest. Nothing is
    /// verified until the content is resolved.
    pub fn insert(&mut self, claimed: SemanticDigest, stored: Vec<u8>) {
        self.entries.insert(claimed, stored);
    }

    fn get(&self, digest: SemanticDigest) -> Option<&[u8]> {
        self.entries.get(&digest).map(Vec::as_slice)
    }
}

/// A refused resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveFailure {
    /// No content under the digest.
    Unavailable,
    /// The stored bytes are malformed.
    Malformed(MalformedReason),
    /// The verified content has another type.
    WrongType {
        /// Type the link expected.
        expected: String,
        /// Type the content has.
        found: String,
    },
}

fn verify(digest: SemanticDigest, stored: &[u8]) -> Result<SemanticValue, MalformedReason> {
    let value = SemanticValue::decode(stored).map_err(|_| MalformedReason::Decode)?;
    match value.digest() {
        Ok(actual) if actual == digest => Ok(value),
        _ => Err(MalformedReason::DigestMismatch),
    }
}

/// Resolve one link by an explicit, bounded read of one node. Links of the
/// resolved value are not followed.
///
/// # Errors
///
/// Returns the distinct [`ResolveFailure`] outcome.
pub fn resolve(basis: &ContentBasis, link: &TypedLink) -> Result<SemanticValue, ResolveFailure> {
    let stored = basis.get(link.target).ok_or(ResolveFailure::Unavailable)?;
    let value = verify(link.target, stored).map_err(ResolveFailure::Malformed)?;
    if value.type_name != link.expected_type {
        return Err(ResolveFailure::WrongType {
            expected: link.expected_type.clone(),
            found: value.type_name,
        });
    }
    Ok(value)
}

/// Kind of candidate refusal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateFailureKind {
    /// The declared work limit would be exceeded.
    WorkExhausted,
    /// A declared target resource ceiling would be exceeded.
    CeilingExceeded(Ceiling),
    /// A request or value bound would be exceeded.
    BoundExceeded,
    /// The value cannot be canonically encoded.
    Unencodable,
    /// A stored form is malformed.
    Malformed(MalformedReason),
    /// Two different stored forms claim one digest.
    ConflictingDefinition,
    /// A link target is in neither the candidate nor its basis.
    Unavailable,
    /// A link target has the wrong type.
    WrongType,
    /// The proposed immutable graph is cyclic.
    Cycle,
}

/// A whole-candidate refusal with its stable subject and the work spent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateFailure {
    /// What failed.
    pub kind: CandidateFailureKind,
    /// The content the failure names, if any.
    pub subject: Option<SemanticDigest>,
    /// Work charged before the refusal.
    pub work_spent: u64,
}

/// One authored occurrence of a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occurrence {
    /// Authored occurrence path.
    pub path: String,
    /// Digest of the value at that path.
    pub digest: SemanticDigest,
}

/// One normalized content obligation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obligation {
    /// Semantic digest.
    pub digest: SemanticDigest,
    /// Verified stored form.
    pub stored: Vec<u8>,
}

#[derive(Debug, Clone)]
struct Request {
    path: String,
    digest: SemanticDigest,
    stored: Vec<u8>,
}

/// Ensure requests collected for one candidate, with a declared work limit.
#[derive(Debug, Clone)]
pub struct EnsureCandidate {
    limit: u64,
    spent: u64,
    ceilings: ResourceCeilings,
    requests: Vec<Request>,
}

fn units(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// Work for one size-metered pass, rounded up and at least one unit.
fn byte_units(stored: &[u8]) -> u64 {
    units(stored.len()).div_ceil(BYTES_PER_WORK_UNIT).max(1)
}

impl EnsureCandidate {
    /// Create an empty candidate with a work limit.
    #[must_use]
    pub const fn new(work_limit: u64) -> Self {
        Self {
            limit: work_limit,
            spent: 0,
            ceilings: ResourceCeilings::unbounded(),
            requests: Vec::new(),
        }
    }

    /// Declare resource ceilings for this candidate.
    #[must_use]
    pub const fn with_ceilings(mut self, ceilings: ResourceCeilings) -> Self {
        self.ceilings = ceilings;
        self
    }

    /// Create an empty candidate under the ceilings a target declares.
    #[must_use]
    pub fn for_target(work_limit: u64, target: &TargetCapabilities) -> Self {
        Self::new(work_limit).with_ceilings(target.ceilings())
    }

    /// Declared ceilings.
    #[must_use]
    pub const fn ceilings(&self) -> ResourceCeilings {
        self.ceilings
    }

    /// Requests recorded so far; a refused request is not recorded.
    #[must_use]
    pub fn request_count(&self) -> usize {
        self.requests.len()
    }

    /// Work charged so far.
    #[must_use]
    pub const fn work_spent(&self) -> u64 {
        self.spent
    }

    fn fail(
        &self,
        kind: CandidateFailureKind,
        subject: Option<SemanticDigest>,
    ) -> CandidateFailure {
        CandidateFailure {
            kind,
            subject,
            work_spent: self.spent,
        }
    }

    fn charge(&mut self, amount: u64) -> Result<(), CandidateFailure> {
        match self.spent.checked_add(amount) {
            Some(total) if total <= self.limit => {
                self.spent = total;
                Ok(())
            }
            _ => Err(self.fail(CandidateFailureKind::WorkExhausted, None)),
        }
    }

    fn admit_request(&self) -> Result<(), CandidateFailure> {
        if self.requests.len() >= MAX_REQUESTS {
            return Err(self.fail(CandidateFailureKind::BoundExceeded, None));
        }
        Ok(())
    }

    // Walk borrowed material before cloning it into a canonical tree. The
    // payload starts one level below the four-element value wrapper.
    fn charge_payload(
        &mut self,
        value: &CanonicalValue,
        depth: usize,
    ) -> Result<(), CandidateFailure> {
        let amount = match value {
            CanonicalValue::Bytes(bytes) => byte_units(bytes),
            CanonicalValue::Text(text) => byte_units(text.as_bytes()),
            _ => 1,
        };
        self.charge(amount)?;
        if depth >= crate::canonical::MAX_CANONICAL_NESTING_DEPTH
            && matches!(value, CanonicalValue::Array(_) | CanonicalValue::Map(_))
        {
            return Err(self.fail(CandidateFailureKind::Unencodable, None));
        }
        match value {
            CanonicalValue::Array(items) => {
                for item in items {
                    self.charge_payload(item, depth + 1)?;
                }
            }
            CanonicalValue::Map(entries) => {
                for (key, item) in entries {
                    self.charge_payload(key, depth + 1)?;
                    self.charge_payload(item, depth + 1)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Ensure a value the compiler digests itself, at an occurrence path.
    /// Charge preparation before encoding, then the digest by stored size.
    /// A refused attempt retains charges for the steps it reached.
    ///
    /// # Errors
    ///
    /// Refuses on the request bound, the work limit or an unencodable value.
    pub fn ensure(
        &mut self,
        path: &str,
        value: &SemanticValue,
    ) -> Result<SemanticDigest, CandidateFailure> {
        self.admit_request()?;
        self.charge(byte_units(path.as_bytes()))?;
        self.charge(byte_units(value.type_name.as_bytes()))?;
        for link in &value.links {
            self.charge(byte_units(link.expected_type.as_bytes()))?;
        }
        self.charge_payload(&value.payload, 1)?;
        let stored = value.stored_bytes().map_err(|error| {
            let kind = if error == ValueError::TooLarge {
                CandidateFailureKind::BoundExceeded
            } else {
                CandidateFailureKind::Unencodable
            };
            self.fail(kind, None)
        })?;
        self.charge(byte_units(&stored))?;
        let digest = value
            .digest()
            .map_err(|_| self.fail(CandidateFailureKind::Unencodable, None))?;
        self.requests.push(Request {
            path: path.to_owned(),
            digest,
            stored,
        });
        Ok(digest)
    }

    /// Ensure imported content with a claimed digest. Charge the path now.
    /// Normalization pays for decoding, comparisons, verification and links.
    ///
    /// # Errors
    ///
    /// Refuses on the request bound, the work limit or an oversized stored form.
    pub fn ensure_stored(
        &mut self,
        path: &str,
        claimed: SemanticDigest,
        stored: Vec<u8>,
    ) -> Result<(), CandidateFailure> {
        self.admit_request()?;
        if stored.len() > MAX_STORED_BYTES {
            return Err(self.fail(CandidateFailureKind::BoundExceeded, None));
        }
        self.charge(byte_units(path.as_bytes()))?;
        self.requests.push(Request {
            path: path.to_owned(),
            digest: claimed,
            stored,
        });
        Ok(())
    }

    /// Normalize the whole candidate against a content basis: decode,
    /// integrity, closure, then digest verification.
    ///
    /// # Errors
    ///
    /// Returns the first refusal in that order with its stable subject.
    pub fn normalize(
        mut self,
        basis: &ContentBasis,
    ) -> Result<NormalizedEnsures, CandidateFailure> {
        // 1. Decode in request order, charging each stored form by size.
        let requests = std::mem::take(&mut self.requests);
        let mut decoded = Vec::with_capacity(requests.len());
        for request in &requests {
            self.charge(byte_units(&request.stored))?;
            let value = SemanticValue::decode(&request.stored).map_err(|_| {
                self.fail(
                    CandidateFailureKind::Malformed(MalformedReason::Decode),
                    Some(request.digest),
                )
            })?;
            decoded.push(value);
        }

        // 2. Integrity: one stored form per claimed digest.
        let mut obligations = BTreeMap::new();
        let mut occurrences = Vec::with_capacity(requests.len());
        let mut conflicts = BTreeSet::new();
        for (request, value) in requests.into_iter().zip(decoded) {
            occurrences.push(Occurrence {
                path: request.path,
                digest: request.digest,
            });
            match obligations.entry(request.digest) {
                std::collections::btree_map::Entry::Occupied(entry) => {
                    self.charge(byte_units(&request.stored))?;
                    let (stored, _) = entry.get();
                    if stored != &request.stored {
                        conflicts.insert(request.digest);
                    }
                }
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert((request.stored, Rc::new(value)));
                }
            }
        }
        if let Some(digest) = conflicts.first() {
            return Err(self.fail(CandidateFailureKind::ConflictingDefinition, Some(*digest)));
        }

        // 3. Closure over obligations and basis, in digest order. Each
        // distinct node is verified once and remembered; traversal charges
        // each edge by its expected type length.
        let mut known: BTreeMap<SemanticDigest, Rc<SemanticValue>> = obligations
            .iter()
            .map(|(digest, (_, value))| (*digest, Rc::clone(value)))
            .collect();
        let mut done = BTreeSet::new();
        for root in obligations.keys() {
            self.close(*root, &mut known, basis, &mut done)?;
        }

        // 4. Digest verification of every obligation, charged by size.
        for (digest, (stored, value)) in &obligations {
            self.charge(byte_units(stored))?;
            if value.digest().as_ref() != Ok(digest) {
                return Err(self.fail(
                    CandidateFailureKind::Malformed(MalformedReason::DigestMismatch),
                    Some(*digest),
                ));
            }
        }

        Ok(NormalizedEnsures {
            obligations: obligations
                .into_iter()
                .map(|(digest, (stored, _))| Obligation { digest, stored })
                .collect(),
            occurrences,
            work_spent: self.spent,
        })
    }

    /// Iterative depth-first closure over obligations and basis. A basis
    /// node reached by closure is verified (re-digested) once, charged by its
    /// size before the work, and its links are closed too; a basis node that
    /// does not verify refuses as `Malformed`, naming it. Declared ceilings
    /// refuse with a typed failure; nothing is truncated.
    fn close(
        &mut self,
        root: SemanticDigest,
        known: &mut BTreeMap<SemanticDigest, Rc<SemanticValue>>,
        basis: &ContentBasis,
        done: &mut BTreeSet<SemanticDigest>,
    ) -> Result<(), CandidateFailure> {
        struct Frame {
            node: SemanticDigest,
            value: Rc<SemanticValue>,
            next: usize,
        }
        let mut active: BTreeSet<SemanticDigest> = BTreeSet::new();
        let mut stack: Vec<Frame> = Vec::new();
        let mut pending = Some(root);
        loop {
            if let Some(node) = pending.take() {
                if done.contains(&node) {
                    continue;
                }
                if active.contains(&node) {
                    return Err(self.fail(CandidateFailureKind::Cycle, Some(node)));
                }
                if self
                    .ceilings
                    .closure_nodes
                    .is_some_and(|limit| done.len() + active.len() >= limit)
                {
                    return Err(self.fail(
                        CandidateFailureKind::CeilingExceeded(Ceiling::ClosureNodes),
                        None,
                    ));
                }
                if self
                    .ceilings
                    .closure_depth
                    .is_some_and(|limit| stack.len() >= limit)
                {
                    return Err(self.fail(
                        CandidateFailureKind::CeilingExceeded(Ceiling::ClosureDepth),
                        None,
                    ));
                }
                let value = self.lookup(node, known, basis)?;
                active.insert(node);
                stack.push(Frame {
                    node,
                    value,
                    next: 0,
                });
            }
            let Some(frame) = stack.last_mut() else {
                return Ok(());
            };
            let Some(link) = frame.value.links.get(frame.next) else {
                let finished = frame.node;
                stack.pop();
                active.remove(&finished);
                done.insert(finished);
                continue;
            };
            frame.next += 1;
            self.charge(byte_units(link.expected_type.as_bytes()))?;
            let child = self.lookup(link.target, known, basis)?;
            if child.type_name != link.expected_type {
                return Err(self.fail(CandidateFailureKind::WrongType, Some(link.target)));
            }
            pending = Some(link.target);
        }
    }

    /// Find a node among obligations and verified basis content. A basis node
    /// is charged by size and verified on first use only.
    fn lookup(
        &mut self,
        node: SemanticDigest,
        known: &mut BTreeMap<SemanticDigest, Rc<SemanticValue>>,
        basis: &ContentBasis,
    ) -> Result<Rc<SemanticValue>, CandidateFailure> {
        if let Some(value) = known.get(&node) {
            return Ok(Rc::clone(value));
        }
        let stored = basis
            .get(node)
            .ok_or_else(|| self.fail(CandidateFailureKind::Unavailable, Some(node)))?;
        self.charge(byte_units(stored))?;
        let value = SemanticValue::decode(stored).map_err(|_| {
            self.fail(
                CandidateFailureKind::Malformed(MalformedReason::Decode),
                Some(node),
            )
        })?;
        self.charge(byte_units(stored))?;
        if value.digest().as_ref() != Ok(&node) {
            return Err(self.fail(
                CandidateFailureKind::Malformed(MalformedReason::DigestMismatch),
                Some(node),
            ));
        }
        let value = Rc::new(value);
        known.insert(node, Rc::clone(&value));
        Ok(value)
    }
}

/// A normalized candidate: one obligation per digest, every occurrence, and
/// the work actually charged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NormalizedEnsures {
    obligations: Vec<Obligation>,
    occurrences: Vec<Occurrence>,
    work_spent: u64,
}

impl NormalizedEnsures {
    /// Obligations in digest order, one per distinct digest.
    #[must_use]
    pub fn obligations(&self) -> &[Obligation] {
        &self.obligations
    }

    /// Every authored occurrence in request order.
    #[must_use]
    pub fn occurrences(&self) -> &[Occurrence] {
        &self.occurrences
    }

    /// Work charged, including coalesced requests. Computational cost is
    /// never refunded by coalescing or by discarding state.
    #[must_use]
    pub const fn work_spent(&self) -> u64 {
        self.work_spent
    }
}

/// Capabilities a target advertises.
#[derive(Debug, Clone, Default)]
pub struct TargetCapabilities {
    names: BTreeSet<String>,
    ceilings: ResourceCeilings,
}

impl TargetCapabilities {
    /// Create from advertised capability names.
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            names: names.into_iter().map(str::to_owned).collect(),
            ceilings: ResourceCeilings::unbounded(),
        }
    }

    /// Declare the resource ceilings this target enforces.
    #[must_use]
    pub const fn with_ceilings(mut self, ceilings: ResourceCeilings) -> Self {
        self.ceilings = ceilings;
        self
    }

    /// The declared resource ceilings.
    #[must_use]
    pub const fn ceilings(&self) -> ResourceCeilings {
        self.ceilings
    }

    fn supports(&self, name: &str) -> bool {
        self.names.contains(name)
    }
}

/// The target does not advertise a required capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityRefused {
    /// The missing capability.
    pub capability: &'static str,
}

/// One emitted ensure for a supporting target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmittedEnsure {
    /// Semantic digest of the content.
    pub digest: SemanticDigest,
    /// Stored form of the content.
    pub stored: Vec<u8>,
}

/// Lower a normalized candidate: each obligation exactly once, in digest
/// order.
///
/// # Errors
///
/// Refuses when the target does not advertise [`VALUE_IDENTITY_CAPABILITY`].
pub fn lower_ensures(
    normalized: &NormalizedEnsures,
    target: &TargetCapabilities,
) -> Result<Vec<EmittedEnsure>, CapabilityRefused> {
    if !target.supports(VALUE_IDENTITY_CAPABILITY) {
        return Err(CapabilityRefused {
            capability: VALUE_IDENTITY_CAPABILITY,
        });
    }
    Ok(normalized
        .obligations
        .iter()
        .map(|obligation| EmittedEnsure {
            digest: obligation.digest,
            stored: obligation.stored.clone(),
        })
        .collect())
}

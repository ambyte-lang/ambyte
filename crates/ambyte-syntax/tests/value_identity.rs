//! Semantic value identity, typed links and ensure candidates (#291).
//!
//! Oracle: `docs/design/semantic-value-identity-v1.md`. The frozen digests
//! were computed by the independent Python encoder in
//! `fixtures/value-identity-v1/vectors.py` before the Rust implementation
//! existed; the Rust code is never used to produce an expectation here.

use ambyte_syntax::value_identity::{
    lower_ensures, resolve, CandidateFailureKind, Ceiling, ContentBasis, EnsureCandidate,
    MalformedReason, ResolveFailure, ResourceCeilings, SemanticDigest, SemanticValue,
    TargetCapabilities, TypedLink, ValueError, BYTES_PER_WORK_UNIT, MAX_LINKS_PER_VALUE,
    MAX_REQUESTS, MAX_STORED_BYTES, VALUE_IDENTITY_CAPABILITY, VALUE_IDENTITY_DOMAIN,
};
use ambyte_syntax::{digest_canonical_artifact, CanonicalValue as V};

const LEAF: &str = "feadbe83d50bc1775d0724bbe05cbb0957c1bff0058b3a0644c155e4f99831b5";
const LEAF_STORED: &str =
    "847765646963742e63616e6f6e6963616c2d63626f722f763169726f70652e4c65616662686980";
const LEAF_AS_TEXT_TYPE: &str = "8a4e9178d8fcb1cb7a9da9fa3d4c39d963797d4dc0a22e14738d097a71e4e34e";
const LEAF_V2: &str = "1c747e730df46ef687dbe2ba637cbf756efb6b8139981934690a7e441151c45a";
const LEAF_OTHER_DOMAIN: &str = "8ef83736055d277da4f9a389459630f7a605ab379e4fe27c7934808eb16fcd08";
const LEAF_OTHER_ENCODING: &str =
    "42eb9aec49beb7daf27240bd98ea79e6cab492c4442e6114592141fa2ea628d0";
const NODE: &str = "078b0e45a430017c60ad9174ecd92d096c2e6a9188e1fed0f2d8246a633272d2";
const NODE_LINK_AS_TEXT: &str = "5fd9dd751363654ac54fa70c9801c83073ffdbdc32bac07414a24730669e5b65";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        use std::fmt::Write as _;
        write!(out, "{byte:02x}").unwrap();
        out
    })
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).unwrap())
        .collect()
}

fn leaf() -> SemanticValue {
    SemanticValue::new("rope.Leaf", V::Text("hi".into()), Vec::new()).unwrap()
}

fn node_over(expected: &str, child: SemanticDigest) -> SemanticValue {
    SemanticValue::new(
        "rope.Node",
        V::Integer(2),
        vec![TypedLink::new(expected, child).unwrap()],
    )
    .unwrap()
}

fn claimed(byte: u8) -> SemanticDigest {
    SemanticDigest::from_bytes([byte; 32])
}

// --- Frozen vectors -----------------------------------------------------------

#[test]
fn leaf_digest_and_stored_form_match_the_independent_vector() {
    let value = leaf();
    assert_eq!(hex(value.digest().unwrap().bytes()), LEAF);
    assert_eq!(hex(&value.stored_bytes().unwrap()), LEAF_STORED);
}

#[test]
fn type_separates_digests_of_equal_payloads() {
    let text = SemanticValue::new("rope.Text", V::Text("hi".into()), Vec::new()).unwrap();
    assert_eq!(hex(text.digest().unwrap().bytes()), LEAF_AS_TEXT_TYPE);
    assert_ne!(text.digest().unwrap(), leaf().digest().unwrap());
}

#[test]
fn a_link_digest_and_its_expected_type_are_digest_inputs() {
    let child = leaf().digest().unwrap();
    assert_eq!(
        hex(node_over("rope.Leaf", child).digest().unwrap().bytes()),
        NODE
    );
    assert_eq!(
        hex(node_over("rope.Text", child).digest().unwrap().bytes()),
        NODE_LINK_AS_TEXT
    );
}

#[test]
fn domain_and_version_separate_digests_of_one_stored_form() {
    let stored = unhex(LEAF_STORED);
    assert_eq!(VALUE_IDENTITY_DOMAIN, "ambyte.value-identity/v1");
    let v1 = digest_canonical_artifact(VALUE_IDENTITY_DOMAIN, &stored).unwrap();
    assert_eq!(hex(v1.bytes()), LEAF);
    let v2 = digest_canonical_artifact("ambyte.value-identity/v2", &stored).unwrap();
    assert_eq!(hex(v2.bytes()), LEAF_V2);
    let other = digest_canonical_artifact("ambyte.other/v1", &stored).unwrap();
    assert_eq!(hex(other.bytes()), LEAF_OTHER_DOMAIN);
}

#[test]
fn the_encoding_name_is_a_digest_input_and_an_unknown_one_does_not_decode() {
    // The same value under another encoding name: a different digest, and
    // this version refuses to decode it.
    let mut stored = unhex(LEAF_STORED);
    let at = stored.windows(2).position(|pair| pair == b"v1").unwrap();
    stored[at + 1] = b'2';
    let other = digest_canonical_artifact(VALUE_IDENTITY_DOMAIN, &stored).unwrap();
    assert_eq!(hex(other.bytes()), LEAF_OTHER_ENCODING);
    assert!(matches!(
        SemanticValue::decode(&stored),
        Err(ValueError::Malformed(_))
    ));
}

#[test]
fn target_identity_is_not_a_digest_input() {
    // Two targets that both support the capability emit the same digest and
    // the same stored bytes for one value.
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("doc", &leaf()).unwrap();
    let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
    let echo = TargetCapabilities::new(["echo.dpo@1", VALUE_IDENTITY_CAPABILITY]);
    let other = TargetCapabilities::new(["other.target@1", VALUE_IDENTITY_CAPABILITY]);
    let a = lower_ensures(&normalized, &echo).unwrap();
    let b = lower_ensures(&normalized, &other).unwrap();
    assert_eq!(a, b);
    assert_eq!(hex(a[0].digest.bytes()), LEAF);
}

#[test]
fn decoding_the_stored_form_round_trips() {
    let decoded = SemanticValue::decode(&unhex(LEAF_STORED)).unwrap();
    assert_eq!(decoded, leaf());
}

#[test]
fn a_value_refuses_an_empty_type_and_too_many_links() {
    assert!(matches!(
        SemanticValue::new("", V::Null, Vec::new()),
        Err(ValueError::EmptyType)
    ));
    let child = leaf().digest().unwrap();
    let links = (0..=MAX_LINKS_PER_VALUE)
        .map(|_| TypedLink::new("rope.Leaf", child).unwrap())
        .collect();
    assert!(matches!(
        SemanticValue::new("rope.Node", V::Null, links),
        Err(ValueError::TooManyLinks)
    ));
}

// --- Bounded resolution -------------------------------------------------------

#[test]
fn resolution_outcomes_are_distinct() {
    let child = leaf();
    let digest = child.digest().unwrap();
    let mut basis = ContentBasis::new();
    basis.insert(digest, child.stored_bytes().unwrap());
    basis.insert(claimed(7), vec![0xff, 0x00]);
    basis.insert(claimed(8), child.stored_bytes().unwrap());

    let ok = resolve(&basis, &TypedLink::new("rope.Leaf", digest).unwrap()).unwrap();
    assert_eq!(ok, child);
    assert_eq!(
        resolve(&basis, &TypedLink::new("rope.Leaf", claimed(6)).unwrap()),
        Err(ResolveFailure::Unavailable)
    );
    assert_eq!(
        resolve(&basis, &TypedLink::new("rope.Leaf", claimed(7)).unwrap()),
        Err(ResolveFailure::Malformed(MalformedReason::Decode))
    );
    assert_eq!(
        resolve(&basis, &TypedLink::new("rope.Leaf", claimed(8)).unwrap()),
        Err(ResolveFailure::Malformed(MalformedReason::DigestMismatch))
    );
    assert_eq!(
        resolve(&basis, &TypedLink::new("rope.Text", digest).unwrap()),
        Err(ResolveFailure::WrongType {
            expected: "rope.Text".into(),
            found: "rope.Leaf".into(),
        })
    );
}

#[test]
fn resolution_does_not_follow_links() {
    // The parent resolves even though its child is absent from the basis.
    let parent = node_over("rope.Leaf", leaf().digest().unwrap());
    let mut basis = ContentBasis::new();
    basis.insert(parent.digest().unwrap(), parent.stored_bytes().unwrap());
    let link = TypedLink::new("rope.Node", parent.digest().unwrap()).unwrap();
    assert_eq!(resolve(&basis, &link).unwrap(), parent);
}

// --- Ensure candidates --------------------------------------------------------

#[test]
fn equal_ensures_emit_once_but_are_charged_twice() {
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("a", &leaf()).unwrap();
    candidate.ensure("b", &leaf()).unwrap();
    assert_eq!(candidate.work_spent(), 8);
    let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
    // Eight preparation units, two decodes, one comparison, one verification; no edges.
    assert_eq!(normalized.work_spent(), 12);
    assert_eq!(normalized.obligations().len(), 1);
    let caps = TargetCapabilities::new([VALUE_IDENTITY_CAPABILITY]);
    let emitted = lower_ensures(&normalized, &caps).unwrap();
    assert_eq!(emitted.len(), 1);
    assert_eq!(emitted[0].stored, unhex(LEAF_STORED));
}

#[test]
fn shared_content_at_two_paths_keeps_both_occurrences() {
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("left", &leaf()).unwrap();
    candidate.ensure("right", &leaf()).unwrap();
    let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
    let occurrences: Vec<(&str, String)> = normalized
        .occurrences()
        .iter()
        .map(|occurrence| (occurrence.path.as_str(), hex(occurrence.digest.bytes())))
        .collect();
    assert_eq!(
        occurrences,
        vec![("left", LEAF.to_owned()), ("right", LEAF.to_owned())]
    );
}

#[test]
fn a_new_parent_may_link_a_new_child_in_either_order() {
    let child = leaf();
    let parent = node_over("rope.Leaf", child.digest().unwrap());
    for order in [[&parent, &child], [&child, &parent]] {
        let mut candidate = EnsureCandidate::new(100);
        for value in order {
            candidate.ensure("p", value).unwrap();
        }
        let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
        assert_eq!(normalized.obligations().len(), 2);
        // Requests: 4 + 5 = 9; normalization: two decodes, one edge, two
        // verifications.
        assert_eq!(normalized.work_spent(), 14);
    }
}

#[test]
fn a_child_in_the_basis_satisfies_closure() {
    let child = leaf();
    let parent = node_over("rope.Leaf", child.digest().unwrap());
    let mut basis = ContentBasis::new();
    basis.insert(child.digest().unwrap(), child.stored_bytes().unwrap());
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("p", &parent).unwrap();
    assert_eq!(candidate.normalize(&basis).unwrap().obligations().len(), 1);
}

#[test]
fn a_missing_child_refuses_the_candidate() {
    let child = leaf().digest().unwrap();
    let mut candidate = EnsureCandidate::new(100);
    candidate
        .ensure("p", &node_over("rope.Leaf", child))
        .unwrap();
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Unavailable);
    assert_eq!(failure.subject, Some(child));
}

#[test]
fn a_child_of_the_wrong_type_refuses_the_candidate() {
    let child = leaf();
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("c", &child).unwrap();
    candidate
        .ensure("p", &node_over("rope.Text", child.digest().unwrap()))
        .unwrap();
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::WrongType);
    assert_eq!(failure.subject, Some(child.digest().unwrap()));
}

#[test]
fn a_cycle_among_claimed_digests_refuses_as_a_cycle() {
    let a = SemanticValue::new(
        "t",
        V::Integer(0),
        vec![TypedLink::new("t", claimed(2)).unwrap()],
    )
    .unwrap();
    let b = SemanticValue::new(
        "t",
        V::Integer(1),
        vec![TypedLink::new("t", claimed(1)).unwrap()],
    )
    .unwrap();
    let mut candidate = EnsureCandidate::new(100);
    candidate
        .ensure_stored("b", claimed(2), b.stored_bytes().unwrap())
        .unwrap();
    candidate
        .ensure_stored("a", claimed(1), a.stored_bytes().unwrap())
        .unwrap();
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Cycle);
    assert_eq!(failure.subject, Some(claimed(1)));
}

#[test]
fn conflicting_definitions_under_one_digest_refuse() {
    let mut candidate = EnsureCandidate::new(100);
    let one = SemanticValue::new("t", V::Integer(1), Vec::new()).unwrap();
    let two = SemanticValue::new("t", V::Integer(2), Vec::new()).unwrap();
    candidate
        .ensure_stored("x", claimed(5), one.stored_bytes().unwrap())
        .unwrap();
    candidate
        .ensure_stored("y", claimed(5), two.stored_bytes().unwrap())
        .unwrap();
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::ConflictingDefinition);
    assert_eq!(failure.subject, Some(claimed(5)));
}

#[test]
fn stored_content_must_decode_and_match_its_claimed_digest() {
    let mut garbage = EnsureCandidate::new(100);
    garbage.ensure_stored("x", claimed(3), vec![0x01]).unwrap();
    let failure = garbage.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::Malformed(MalformedReason::Decode)
    );

    let mut mismatch = EnsureCandidate::new(100);
    mismatch
        .ensure_stored("x", claimed(3), leaf().stored_bytes().unwrap())
        .unwrap();
    let failure = mismatch.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::Malformed(MalformedReason::DigestMismatch)
    );
    assert_eq!(failure.subject, Some(claimed(3)));
}

#[test]
fn a_mutable_name_in_a_payload_stays_inert() {
    // Structural evidence: the payload names a mutable place that exists
    // nowhere, and normalization against an empty basis still succeeds.
    // The module has no operation that reads a mutable name.
    let named = SemanticValue::new(
        "doc.Pointer",
        V::Array(vec![
            V::Text("mutable-name".into()),
            V::Text("doc.main".into()),
        ]),
        Vec::new(),
    )
    .unwrap();
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("n", &named).unwrap();
    let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
    assert_eq!(normalized.obligations().len(), 1);
}

#[test]
fn work_is_refused_before_it_is_spent() {
    let mut candidate = EnsureCandidate::new(9);
    candidate.ensure("a", &leaf()).unwrap();
    // A parent costs 5; only 5 remain, so it fits. The next leaf does not.
    candidate
        .ensure("p", &node_over("rope.Leaf", leaf().digest().unwrap()))
        .unwrap();
    let failure = candidate.ensure("b", &leaf()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::WorkExhausted);
    assert_eq!(failure.work_spent, 9);
    assert_eq!(candidate.request_count(), 2);
    assert_eq!(candidate.work_spent(), 9);
    // Normalization needs more work than remains.
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::WorkExhausted);
}

#[test]
fn an_unsupported_target_refuses_the_capability() {
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("a", &leaf()).unwrap();
    let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
    let echo_today = TargetCapabilities::new(["echo.dpo@1"]);
    let refusal = lower_ensures(&normalized, &echo_today).unwrap_err();
    assert_eq!(refusal.capability, VALUE_IDENTITY_CAPABILITY);
}

#[test]
fn closure_walks_into_the_basis() {
    // A basis node whose own child is missing does not satisfy closure.
    let grandchild = leaf().digest().unwrap();
    let child = node_over("rope.Leaf", grandchild);
    let parent = SemanticValue::new(
        "rope.Root",
        V::Null,
        vec![TypedLink::new("rope.Node", child.digest().unwrap()).unwrap()],
    )
    .unwrap();
    let mut basis = ContentBasis::new();
    basis.insert(child.digest().unwrap(), child.stored_bytes().unwrap());
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("r", &parent).unwrap();
    let failure = candidate.normalize(&basis).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Unavailable);
    assert_eq!(failure.subject, Some(grandchild));
}

#[test]
fn a_basis_node_that_does_not_verify_is_malformed() {
    let child = leaf();
    let mut basis = ContentBasis::new();
    basis.insert(claimed(4), child.stored_bytes().unwrap());
    let mut candidate = EnsureCandidate::new(100);
    candidate
        .ensure("p", &node_over("rope.Leaf", claimed(4)))
        .unwrap();
    let failure = candidate.normalize(&basis).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::Malformed(MalformedReason::DigestMismatch)
    );
    assert_eq!(failure.subject, Some(claimed(4)));
}

#[test]
fn decode_precedes_integrity() {
    let one = SemanticValue::new("t", V::Integer(1), Vec::new()).unwrap();
    let two = SemanticValue::new("t", V::Integer(2), Vec::new()).unwrap();
    let mut candidate = EnsureCandidate::new(100);
    candidate
        .ensure_stored("x", claimed(5), one.stored_bytes().unwrap())
        .unwrap();
    candidate
        .ensure_stored("y", claimed(5), two.stored_bytes().unwrap())
        .unwrap();
    candidate
        .ensure_stored("z", claimed(9), vec![0x01])
        .unwrap();
    let failure = candidate.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::Malformed(MalformedReason::Decode)
    );
    assert_eq!(failure.subject, Some(claimed(9)));
}

#[test]
fn integrity_precedes_closure_and_closure_precedes_digest_verification() {
    let one = SemanticValue::new("t", V::Integer(1), Vec::new()).unwrap();
    let two = SemanticValue::new("t", V::Integer(2), Vec::new()).unwrap();
    let missing = node_over("rope.Leaf", claimed(6));
    let mut conflicted = EnsureCandidate::new(100);
    conflicted.ensure("m", &missing).unwrap();
    conflicted
        .ensure_stored("x", claimed(5), one.stored_bytes().unwrap())
        .unwrap();
    conflicted
        .ensure_stored("y", claimed(5), two.stored_bytes().unwrap())
        .unwrap();
    let failure = conflicted.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::ConflictingDefinition);

    // A digest mismatch and a missing child: closure is reported first.
    let mut both = EnsureCandidate::new(100);
    both.ensure("m", &missing).unwrap();
    both.ensure_stored("x", claimed(5), one.stored_bytes().unwrap())
        .unwrap();
    let failure = both.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Unavailable);
}

#[test]
fn an_unencodable_value_keeps_preparation_work() {
    // Canonical CBOR has no integer beyond 64 bits.
    let big = SemanticValue::new("t", V::Integer(i128::MAX), Vec::new()).unwrap();
    let mut candidate = EnsureCandidate::new(100);
    let failure = candidate.ensure("b", &big).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Unencodable);
    assert_eq!(failure.work_spent, 3);
    assert_eq!(candidate.request_count(), 0);
}

#[test]
fn the_request_bound_refuses_the_next_request_unrecorded() {
    let mut candidate = EnsureCandidate::new(u64::MAX);
    for _ in 0..MAX_REQUESTS {
        candidate.ensure("a", &leaf()).unwrap();
    }
    let failure = candidate.ensure("a", &leaf()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::BoundExceeded);
    assert_eq!(failure.subject, None);
    assert_eq!(failure.work_spent, 256);
    let failure = candidate
        .ensure_stored("s", claimed(1), leaf().stored_bytes().unwrap())
        .unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::BoundExceeded);
    assert_eq!(candidate.request_count(), MAX_REQUESTS);
}

#[test]
fn oversized_forms_charge_only_attempted_preparation() {
    let big = SemanticValue::new("t", V::Bytes(vec![0; MAX_STORED_BYTES]), Vec::new()).unwrap();
    let mut candidate = EnsureCandidate::new(1026);
    let failure = candidate.ensure("b", &big).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::BoundExceeded);
    assert_eq!(failure.work_spent, 1026);
    let failure = candidate
        .ensure_stored("s", claimed(1), vec![0; MAX_STORED_BYTES + 1])
        .unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::BoundExceeded);
    assert_eq!(failure.subject, None);
    assert_eq!(failure.work_spent, 1026);
    assert_eq!(candidate.request_count(), 0);
}

fn basis_chain(length: usize) -> (ContentBasis, SemanticValue) {
    let mut basis = ContentBasis::new();
    let mut top = leaf();
    for _ in 0..length {
        let digest = top.digest().unwrap();
        basis.insert(digest, top.stored_bytes().unwrap());
        top = SemanticValue::new(
            "c",
            V::Null,
            vec![TypedLink::new(top.type_name(), digest).unwrap()],
        )
        .unwrap();
    }
    (basis, top)
}

const CHAIN_NODES: usize = 300;

#[test]
fn no_universal_closure_cap_remains() {
    // A chain longer than the old 256-node cap closes by default; only the
    // work limit and any declared ceiling bound it.
    let (basis, top) = basis_chain(CHAIN_NODES);
    let mut candidate = EnsureCandidate::new(u64::MAX);
    candidate.ensure("t", &top).unwrap();
    assert!(candidate.normalize(&basis).is_ok());
}

#[test]
fn a_declared_node_ceiling_refuses_with_its_type_one_over_and_passes_at_it() {
    // The obligation plus `length` basis nodes are CHAIN visits.
    let ceilings = ResourceCeilings::unbounded().with_closure_nodes(10);
    let (basis, top) = basis_chain(10);
    let mut candidate = EnsureCandidate::new(u64::MAX).with_ceilings(ceilings);
    candidate.ensure("t", &top).unwrap();
    let failure = candidate.normalize(&basis).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::CeilingExceeded(Ceiling::ClosureNodes)
    );

    let (basis, top) = basis_chain(9);
    let mut candidate = EnsureCandidate::new(u64::MAX).with_ceilings(ceilings);
    candidate.ensure("t", &top).unwrap();
    assert!(candidate.normalize(&basis).is_ok());
}

#[test]
fn a_declared_depth_ceiling_refuses_with_its_type_one_over_and_passes_at_it() {
    let ceilings = ResourceCeilings::unbounded().with_closure_depth(10);
    let (basis, top) = basis_chain(10);
    let mut candidate = EnsureCandidate::new(u64::MAX).with_ceilings(ceilings);
    candidate.ensure("t", &top).unwrap();
    let failure = candidate.normalize(&basis).unwrap_err();
    assert_eq!(
        failure.kind,
        CandidateFailureKind::CeilingExceeded(Ceiling::ClosureDepth)
    );

    let (basis, top) = basis_chain(9);
    let mut candidate = EnsureCandidate::new(u64::MAX).with_ceilings(ceilings);
    candidate.ensure("t", &top).unwrap();
    assert!(candidate.normalize(&basis).is_ok());
}

#[test]
fn ceilings_are_inspectable_and_a_target_declares_them() {
    assert_eq!(ResourceCeilings::unbounded().closure_nodes(), None);
    assert_eq!(ResourceCeilings::unbounded().closure_depth(), None);
    let ceilings = ResourceCeilings::unbounded()
        .with_closure_nodes(7)
        .with_closure_depth(3);
    assert_eq!(ceilings.closure_nodes(), Some(7));
    assert_eq!(ceilings.closure_depth(), Some(3));
    let target = TargetCapabilities::new([VALUE_IDENTITY_CAPABILITY]).with_ceilings(ceilings);
    assert_eq!(target.ceilings(), ceilings);
    let candidate = EnsureCandidate::for_target(5, &target);
    assert_eq!(candidate.ceilings(), ceilings);
}

fn big_leaf() -> SemanticValue {
    SemanticValue::new("big", V::Bytes(vec![7; 600_000]), Vec::new()).unwrap()
}

/// A parent whose `links` links all reach one large basis node.
fn parent_of_shared_big(links: usize) -> (ContentBasis, SemanticValue) {
    let big = big_leaf();
    let digest = big.digest().unwrap();
    let mut basis = ContentBasis::new();
    basis.insert(digest, big.stored_bytes().unwrap());
    let link = TypedLink::new("big", digest).unwrap();
    let parent = SemanticValue::new("p", V::Null, vec![link; links]).unwrap();
    (basis, parent)
}

#[test]
fn shared_basis_content_is_charged_for_its_bytes_once() {
    let links = MAX_LINKS_PER_VALUE;
    let (basis, parent) = parent_of_shared_big(links);
    let stored = u64::try_from(big_leaf().stored_bytes().unwrap().len()).unwrap();
    let verify = stored.div_ceil(BYTES_PER_WORK_UNIT);
    let mut candidate = EnsureCandidate::new(u64::MAX);
    candidate.ensure("p", &parent).unwrap();
    let ensure = candidate.work_spent();
    let spent = candidate.normalize(&basis).unwrap().work_spent();
    // decode 1, one unit per edge, the shared node decoded and verified once by size, the
    // obligation verified once.
    let links = u64::try_from(links).unwrap();
    assert_eq!(spent - ensure, 1 + links + 2 * verify + 1);
}

#[test]
fn verification_work_is_charged_before_it_is_done() {
    let (basis, parent) = parent_of_shared_big(1);
    // Parent preparation 5, decode 1 and edge 1. Each child pass
    // needs 586 units. A refused pass leaves the earlier charges intact.
    for (limit, spent) in [(592, 7), (593, 593), (1178, 593), (1179, 1179)] {
        let mut candidate = EnsureCandidate::new(limit);
        candidate.ensure("p", &parent).unwrap();
        let failure = candidate.normalize(&basis).unwrap_err();
        assert_eq!(failure.kind, CandidateFailureKind::WorkExhausted);
        assert_eq!(failure.work_spent, spent);
    }
    let mut exact = EnsureCandidate::new(1180);
    exact.ensure("p", &parent).unwrap();
    assert_eq!(exact.normalize(&basis).unwrap().work_spent(), 1180);
}

#[test]
fn verifying_an_obligation_is_charged() {
    // Two equal leaves: ensure 8, decode 2, one comparison and one verification of the single
    // obligation.
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure("a", &leaf()).unwrap();
    candidate.ensure("b", &leaf()).unwrap();
    assert_eq!(
        candidate
            .normalize(&ContentBasis::new())
            .unwrap()
            .work_spent(),
        12
    );
}

#[test]
fn closure_charges_each_edge_before_checking_it() {
    // A missing child: request 5, decode 1, the edge charged before lookup.
    let mut missing = EnsureCandidate::new(100);
    missing
        .ensure("p", &node_over("rope.Leaf", claimed(6)))
        .unwrap();
    let failure = missing.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::Unavailable);
    assert_eq!(failure.work_spent, 7);

    // With exactly six units the edge cannot be paid for.
    let mut short = EnsureCandidate::new(6);
    short
        .ensure("p", &node_over("rope.Leaf", claimed(6)))
        .unwrap();
    let failure = short.normalize(&ContentBasis::new()).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::WorkExhausted);
    assert_eq!(failure.work_spent, 6);
}

#[test]
fn imported_content_pays_its_edges_at_closure() {
    let child = leaf();
    let parent = node_over("rope.Leaf", child.digest().unwrap());
    let mut candidate = EnsureCandidate::new(100);
    candidate
        .ensure_stored(
            "p",
            parent.digest().unwrap(),
            parent.stored_bytes().unwrap(),
        )
        .unwrap();
    candidate
        .ensure_stored("c", child.digest().unwrap(), child.stored_bytes().unwrap())
        .unwrap();
    assert_eq!(candidate.work_spent(), 2);
    // Two decodes, one edge and two verifications.
    assert_eq!(
        candidate
            .normalize(&ContentBasis::new())
            .unwrap()
            .work_spent(),
        7
    );
}

#[test]
fn preparation_charges_payload_nodes_and_variable_width_fields() {
    let value = SemanticValue::new(
        &"t".repeat(1025),
        V::Map(vec![(
            V::Text("x".into()),
            V::Array(vec![V::Bytes(vec![0; 2049]), V::Null]),
        )]),
        vec![TypedLink::new(&"e".repeat(1025), claimed(1)).unwrap()],
    )
    .unwrap();
    let mut candidate = EnsureCandidate::new(100);
    candidate.ensure(&"p".repeat(1025), &value).unwrap();
    // Path 2, type 2, link 2, map 1, key 1, array 1, bytes 3, null 1, digest 5.
    assert_eq!(candidate.work_spent(), 18);
}

#[test]
fn failed_preparation_keeps_the_spent_prefix() {
    // The first request reaches the digest step with only one unit left.
    let value = SemanticValue::new("t", V::Bytes(vec![0; 1025]), vec![]).unwrap();
    let mut candidate = EnsureCandidate::new(5);
    let failure = candidate.ensure("p", &value).unwrap_err();
    assert_eq!(failure.kind, CandidateFailureKind::WorkExhausted);
    assert_eq!(failure.work_spent, 4);
    assert_eq!(candidate.request_count(), 0);
    let retry = candidate.ensure("p", &value).unwrap_err();
    assert_eq!(retry.work_spent, 5);
    assert_eq!(candidate.request_count(), 0);
}

#[test]
fn coalescing_preserves_every_pass_over_imported_bytes() {
    let value = SemanticValue::new("t", V::Bytes(vec![0; 1025]), vec![]).unwrap();
    let digest = value.digest().unwrap();
    for copies in 1..=8 {
        let mut candidate = EnsureCandidate::new(u64::MAX);
        for _ in 0..copies {
            candidate
                .ensure_stored("p", digest, value.stored_bytes().unwrap())
                .unwrap();
        }
        let normalized = candidate.normalize(&ContentBasis::new()).unwrap();
        // One path and two decode units per request, two per repeat
        // comparison and one two-unit digest check for the shared value.
        assert_eq!(normalized.work_spent(), copies * 3 + (copies - 1) * 2 + 2);
        assert_eq!(normalized.obligations().len(), 1);
    }
}

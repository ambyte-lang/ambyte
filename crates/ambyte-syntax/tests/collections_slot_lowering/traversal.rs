//! Behavioral oracles for the compiler-side traversal contract.
#[path = "offer.rs"]
mod offer;
use super::*;

const MANIFEST: &str =
    include_str!("../../../../fixtures/lang/collections-traversal/collections.lawpack.json");
const SOURCE: &str = include_str!("../../../../fixtures/lang/collections-traversal/Scan.ambyte");

fn scan() -> Compiled {
    compile_with(SOURCE, &serde_json::from_str(MANIFEST).unwrap())
}

#[test]
fn traversal_fold_requires_both_features() {
    let program = scan();
    assert_eq!(
        collections_features_used(&program.context, &program.core),
        [CollectionsFeature::Slot, CollectionsFeature::Traversal]
    );
}

use ambyte_syntax::collections_artifact::{Collection, OwnerComponent};
use ambyte_syntax::collections_lowering::traversal::{
    lower_traversal, Entry, Observation, Snapshot, Traversal,
};
use ambyte_syntax::collections_lowering::SlotLoweringErrorKind as K;

fn input() -> CanonicalValue {
    record(&[
        ("anchor", bytes(&[7; 32])),
        ("shelf", shelf()),
        ("needle", bytes(b"b")),
    ])
}

fn bounded(input: &CanonicalValue) -> SlotCandidateBinding<'_> {
    binding(
        input,
        Limits {
            scan: 8,
            results: 8,
            work: 128,
            ..limits()
        },
    )
}

fn observation(program: &Compiled, pairs: &[(u8, u8)]) -> Snapshot {
    let digest = sha256_bytes(&program.manifest_digest);
    let resource = |id: &str| ResourceRef {
        id: id.into(),
        digest,
    };
    Snapshot {
        basis: bounded(&input()).basis,
        collection: Collection {
            namespace: resource("ambyte.collections@1"),
            root: root(),
            owner: vec![OwnerComponent {
                field: "shelves".into(),
                key: TypedValue {
                    ty: resource("ambyte.collections@1.Key"),
                    value: bytes(b"s1"),
                },
            }],
            field: "items".into(),
        },
        observation: Observation::Complete {
            membership: pairs.iter().map(|(k, _)| vec![*k]).collect(),
            inspected: pairs
                .iter()
                .map(|(k, v)| Entry {
                    key: vec![*k],
                    value: vec![*v],
                })
                .collect(),
        },
    }
}

fn lower(p: &Compiled, b: &SlotCandidateBinding<'_>, s: &Snapshot) -> Result<Traversal, K> {
    lower_traversal(&p.context, &p.core, "scan", b, s).map_err(|e| e.kind())
}

fn filtered_source(kind: &str) -> String {
    let mut source = SOURCE
        .replace("coll.iter(", &format!("coll.{kind}("))
        .replace("field: \"items\"", "field: \"items\", value: input.needle");
    if kind == "removeEqual" {
        source = source
            .replace(
                "incomplete(focus)",
                "notEmpty(focus) => coll.NotEmpty,\n      incomplete(focus)",
            )
            .replace(
                "  let initial:",
                r"  let settled: coll.Done = coll.commit({})
    else {
      capacity(done) => coll.Capacity,
      ownerSurvival(done) => coll.OwnerSurvival,
      duplicateMutation(done) => coll.DuplicateMutation,
    };
  let initial:",
            );
    }
    source
}

fn filtered(kind: &str) -> Compiled {
    compile_with(
        &filtered_source(kind),
        &serde_json::from_str(MANIFEST).unwrap(),
    )
}

#[test]
fn empty_and_maximum_keep_the_range_and_each_inspection() {
    let p = scan();
    let data = input();
    let b = bounded(&data);
    for count in [0_u8, 1, 8] {
        let pairs = (0..count).map(|k| (k, 9 - k)).collect::<Vec<_>>();
        let snapshot = observation(&p, &pairs);
        let plan = lower(&p, &b, &snapshot).unwrap();
        assert_eq!(plan.entries().len(), usize::from(count));
        assert_eq!(plan.work_used(), 3 + 3 * u64::from(count));
        assert_eq!(plan.support().len(), usize::from(count) + 2);
        assert_eq!(
            plan.support()[usize::from(count)].subject,
            SupportSubject::Collection(snapshot.collection)
        );
        assert_eq!(plan.support().last().unwrap().kind, SupportKind::Owner);
        assert_eq!(plan.removals(), []);
        assert_eq!(plan.basis(), &b.basis);
    }
}

#[test]
fn removing_equal_bytes_uses_storage_keys_and_retains_excluded_payloads() {
    let p = filtered("removeEqual");
    let data = input();
    let b = bounded(&data);
    let s = observation(&p, &[(b'a', b'b'), (b'b', b'c')]);
    let plan = lower(&p, &b, &s).unwrap();
    assert_eq!(
        plan.entries(),
        [Entry {
            key: b"a".to_vec(),
            value: b"b".to_vec()
        }]
    );
    assert_eq!(plan.inspected()[1].value, b"c");
    assert_eq!(plan.removals().len(), 1);
    assert_eq!(plan.removals()[0].key.value, bytes(b"a"));
    assert_eq!(plan.work_used(), 14);
    assert_eq!(
        plan.support().iter().map(|f| f.kind).collect::<Vec<_>>(),
        [
            SupportKind::Slot,
            SupportKind::Slot,
            SupportKind::Range,
            SupportKind::Owner,
            SupportKind::Children
        ]
    );
    let SupportSubject::Place(excluded) = &plan.support()[1].subject else {
        panic!("slot")
    };
    assert_eq!(excluded.key.value, bytes(b"b"));
    assert_eq!(
        plan.support()[4].subject,
        SupportSubject::Place(plan.removals()[0].clone())
    );
}

#[test]
fn empty_filter_still_charges_all_physical_reads() {
    let p = filtered("iterEqual");
    let data = input();
    let mut b = bounded(&data);
    b.limits.results = 0;
    let s = observation(&p, &[(1, 2), (2, 3)]);
    let plan = lower(&p, &b, &s).unwrap();
    assert_eq!(plan.entries(), []);
    assert_eq!(plan.work_used(), 7);
    assert_eq!(plan.support().len(), 4);
    for limits in [
        Limits {
            scan: 1,
            ..b.limits
        },
        Limits {
            work: 6,
            ..b.limits
        },
        Limits {
            owner_depth: 0,
            ..b.limits
        },
        Limits {
            requests: 0,
            ..b.limits
        },
    ] {
        assert_eq!(
            lower(&p, &binding(&data, limits), &s).unwrap_err(),
            K::TraversalBound
        );
    }
    assert_eq!(
        lower(&p, &b, &observation(&p, &[(1, b'b')])).unwrap_err(),
        K::TraversalBound
    );
}

#[test]
fn incomplete_foreign_and_malformed_evidence_refuse() {
    let p = scan();
    let data = input();
    let mut b = bounded(&data);
    let mut s = observation(&p, &[]);
    s.observation = Observation::Incomplete;
    assert_eq!(lower(&p, &b, &s).unwrap_err(), K::IncompleteTraversal);
    for pairs in [[(1, 1), (1, 2)], [(2, 1), (1, 2)]] {
        assert_eq!(
            lower(&p, &b, &observation(&p, &pairs)).unwrap_err(),
            K::InvalidTraversalEvidence
        );
    }
    s.observation = Observation::Complete {
        membership: vec![vec![1]],
        inspected: vec![],
    };
    assert_eq!(lower(&p, &b, &s).unwrap_err(), K::InvalidTraversalEvidence);
    let mut foreign = observation(&p, &[]);
    foreign.basis.snapshot.push(1);
    assert_eq!(lower(&p, &b, &foreign).unwrap_err(), K::BasisMismatch);
    let mut other = observation(&p, &[]);
    other.collection.field = "other".into();
    assert_eq!(
        lower(&p, &b, &other).unwrap_err(),
        K::InvalidTraversalEvidence
    );
    b.evidence = &|key| {
        let mut fact = evidence(key);
        fact.ty.id.clear();
        fact
    };
    assert_eq!(
        lower(&p, &b, &observation(&p, &[])).unwrap_err(),
        K::InvalidTraversalEvidence
    );
}

#[test]
fn traversal_requires_explicit_compatible_offer_and_refuses_slot_lowering() {
    let p = scan();
    let data = input();
    let b = bounded(&data);
    let plan = lower(&p, &b, &observation(&p, &[])).unwrap();
    assert_eq!(plan.requirement().features, ["slot", "traversal"]);
    let offer = offer::compatible(&p, &["slot", "traversal"]);
    plan.admit(Some(&offer)).unwrap();
    let offer = offer::compatible(&p, &["slot"]);
    let refused = plan.admit(Some(&offer)).unwrap_err();
    assert_eq!(
        refused.kind(),
        CollectionsCapabilityFailureKind::UnsupportedFeature
    );
    assert_eq!(refused.feature(), Some(CollectionsFeature::Traversal));
    assert_eq!(
        plan.admit(None).unwrap_err().kind(),
        CollectionsCapabilityFailureKind::UnsupportedFeature
    );
    assert_eq!(
        lower_slot_candidate(&p.context, &p.core, "scan", &b)
            .unwrap_err()
            .kind(),
        K::TraversalRequired
    );
}

#[test]
fn nested_scans_cannot_reset_the_operation_limits() {
    let (head, tail) = SOURCE.split_once("  let entries:").unwrap();
    let (scan, _) = tail.split_once("  let initial:").unwrap();
    let source = format!(
        "{head}  if input.anchor == input.anchor {{\n  let entries:{scan}  }}\n  return 0u64;\n}}"
    );
    let p = compile_with(&source, &serde_json::from_str(MANIFEST).unwrap());
    assert_eq!(
        collections_features_used(&p.context, &p.core),
        [CollectionsFeature::Slot, CollectionsFeature::Traversal]
    );
    assert_eq!(
        lower(&p, &bounded(&input()), &observation(&p, &[])).unwrap_err(),
        K::SlotEffectUnderControl
    );
}

#[test]
fn missing_commit_cannot_authorize_removal() {
    let source = SOURCE
        .replace("coll.iter(", "coll.removeEqual(")
        .replace("field: \"items\"", "field: \"items\", value: input.needle")
        .replace(
            "incomplete(focus)",
            "notEmpty(focus) => coll.NotEmpty,\n      incomplete(focus)",
        );
    rejects_failure_map(&source);
    let mut p = filtered("removeEqual");
    let body = &mut p.core.intents.get_mut("scan").unwrap().body;
    let commit = body
        .nodes
        .iter()
        .position(|node| {
            matches!(
                node, ambyte_syntax::CoreNode::Effect { obstruction_map, .. }
                    if obstruction_map.contains_key("ownerSurvival")
            )
        })
        .unwrap();
    body.nodes.remove(commit);
    assert_eq!(
        lower(&p, &bounded(&input()), &observation(&p, &[])).unwrap_err(),
        K::SourceLaw
    );
}

fn rejects_failure_map(source: &str) {
    let errors = compile_to_core(&parse_module(source).unwrap(), &scan().context)
        .expect_err("missing operation failures");
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].kind,
        ambyte_syntax::CompilerErrorKind::UndeclaredOperationFailures
    );
}

const FAILURES: [&str; 3] = ["capacity", "ownerSurvival", "duplicateMutation"];

#[test]
fn removal_source_requires_every_failure_arm() {
    for key in FAILURES {
        let source = filtered_source("removeEqual");
        let arm = source
            .lines()
            .find(|line| line.trim_start().starts_with(&format!("{key}(done)")))
            .unwrap();
        rejects_failure_map(&source.replace(arm, ""));
    }
}

#[test]
fn removal_lowering_rechecks_each_commit_arm() {
    for key in FAILURES {
        let mut p = filtered("removeEqual");
        let body = &mut p.core.intents.get_mut("scan").unwrap().body;
        assert!(body.nodes.iter_mut().any(|node| match node {
            ambyte_syntax::CoreNode::Effect {
                obstruction_map, ..
            } => obstruction_map.remove(key).is_some(),
            _ => false,
        }));
        assert_eq!(
            lower(&p, &bounded(&input()), &observation(&p, &[])).unwrap_err(),
            K::SourceLaw
        );
    }
}

#[test]
fn emitted_obligations_refuse_slot_only_consumers() {
    use ambyte_syntax::canonical::{decode_canonical_cbor, digest_canonical_artifact};
    use ambyte_syntax::collections_artifact::{
        CollectionsArtifact, COLLECTIONS_ARTIFACT_API_VERSION,
    };
    let p = filtered("removeEqual");
    let plan = lower(
        &p,
        &bounded(&input()),
        &observation(&p, &[(b'a', b'b'), (b'b', b'c')]),
    )
    .unwrap();
    let pair = plan
        .admit(Some(&offer::compatible(&p, &["slot", "traversal"])))
        .unwrap()
        .encode()
        .unwrap();
    for encoded in [&pair.reading, &pair.candidate] {
        assert_eq!(
            CollectionsArtifact::decode(encoded, encoded.len())
                .unwrap_err()
                .kind(),
            CollectionsArtifactErrorKind::UnsupportedFeature
        );
    }
    let read = input_field(&decode_canonical_cbor(&pair.reading).unwrap(), "body");
    let candidate = input_field(&decode_canonical_cbor(&pair.candidate).unwrap(), "body");
    assert_eq!(
        input_field(&read, "basis"),
        input_field(&candidate, "basis")
    );
    assert_eq!(input_field(&read, "workUsed"), CanonicalValue::Integer(8));
    assert_eq!(
        input_field(&candidate, "workUsed"),
        CanonicalValue::Integer(14)
    );
    let array = |v: CanonicalValue| match v {
        CanonicalValue::Array(v) => v,
        _ => panic!("array required"),
    };
    let entries = array(input_field(&input_field(&read, "status"), "entries"));
    assert_eq!(entries.len(), 1);
    assert_eq!(
        input_field(&input_field(&entries[0], "key"), "value"),
        bytes(b"a")
    );
    assert_eq!(
        input_field(&input_field(&entries[0], "value"), "value"),
        bytes(b"b")
    );
    let support = array(input_field(&read, "support"));
    assert_eq!(support.len(), 4);
    assert_eq!(
        input_field(
            &input_field(&input_field(&support[1], "subject"), "key"),
            "value"
        ),
        bytes(b"b")
    );
    assert_eq!(array(input_field(&candidate, "support")).len(), 5);
    let requests = array(input_field(&candidate, "requests"));
    assert_eq!(requests.len(), 2);
    assert_eq!(
        input_field(&requests[0], "kind"),
        CanonicalValue::Text("iter".into())
    );
    assert_eq!(
        array(input_field(&candidate, "mutations")),
        [requests[1].clone()]
    );
    let digest = |raw: &[u8]| {
        digest_canonical_artifact(COLLECTIONS_ARTIFACT_API_VERSION, raw)
            .unwrap()
            .to_review_string()
    };
    assert_eq!(
        [digest(&pair.reading), digest(&pair.candidate)],
        [
            "sha256:ef53c7785fcd72d655260aff3e7c5009cf49fb1056464053e8f54fda0811d8cc",
            "sha256:1b33728842759c149b219320ad77b68fd116d1cb86b68ad23660ca2c679dd689"
        ]
    );
}

#[test]
fn unavailable_is_distinct_from_partial_coverage() {
    let p = scan();
    let mut s = observation(&p, &[]);
    s.observation = Observation::Unavailable;
    assert_eq!(
        lower(&p, &bounded(&input()), &s).unwrap_err(),
        K::UnavailableTraversal
    );
}

#[test]
fn duplicate_anchor_cannot_hide_a_substituted_basis() {
    let p = scan();
    let mut data = input();
    let CanonicalValue::Map(items) = &mut data else {
        panic!("record")
    };
    items.push((CanonicalValue::Text("anchor".into()), bytes(&[8; 32])));
    let b = bounded(&data);
    assert_eq!(
        lower(&p, &b, &observation(&p, &[])).unwrap_err(),
        K::InputMismatch
    );
}

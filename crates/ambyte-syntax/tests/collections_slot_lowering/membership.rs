//! Compiler witnesses for the combined membership profile.
use super::*;
const SOURCE: &str =
    include_str!("../../../../fixtures/lang/collections-membership/Restock.ambyte");
const MANIFEST: &str =
    include_str!("../../../../fixtures/lang/collections-membership/collections.lawpack.json");

fn build(source: &str) -> Compiled {
    compile_with(source, &serde_json::from_str(MANIFEST).unwrap())
}

#[test]
fn no_downgrade() {
    let p = build(SOURCE);
    assert_eq!(collections_features_used(&p.context, &p.core).len(), 3);
}

use ambyte_syntax::collections_artifact::{Collection, FailureCode as F, OwnerComponent, Subject};
use ambyte_syntax::collections_capability::admit_collections_package;
use ambyte_syntax::collections_lowering::membership::{
    lower_membership, Extent, Failure, Plan, Reading, Snapshot,
};
use ambyte_syntax::collections_lowering::traversal::Entry;

fn input(fresh: &[u8], payload: CanonicalValue) -> CanonicalValue {
    record(&[
        ("anchor", bytes(&[7; 32])),
        ("root", CanonicalValue::Array(vec![])),
        ("shelf", shelf()),
        ("fresh", bytes(fresh)),
        ("kept", bytes(b"s1")),
        ("gone", bytes(b"gone")),
        ("payload", payload),
    ])
}

fn normal() -> CanonicalValue {
    input(b"fresh", bytes(b"west"))
}

fn bounds() -> Limits {
    Limits {
        scan: 1,
        results: 1,
        ..limits()
    }
}

fn snapshot(p: &Compiled) -> Snapshot {
    let digest = sha256_bytes(&p.manifest_digest);
    let shelves = Collection {
        namespace: ResourceRef {
            id: "ambyte.collections@1".into(),
            digest,
        },
        root: root(),
        field: "shelves".into(),
        owner: vec![],
    };
    let items = Collection {
        field: "items".into(),
        owner: vec![OwnerComponent {
            field: "shelves".into(),
            key: TypedValue {
                ty: ResourceRef {
                    id: "ambyte.collections@1.Key".into(),
                    digest,
                },
                value: bytes(b"s1"),
            },
        }],
        ..shelves.clone()
    };
    Snapshot {
        basis: binding(&normal(), bounds()).basis,
        extents: vec![
            Extent {
                collection: shelves,
                capacity: 1,
                entries: vec![Entry {
                    key: b"s1".to_vec(),
                    value: b"east".to_vec(),
                }],
            },
            Extent {
                collection: items,
                capacity: 1,
                entries: vec![Entry {
                    key: b"gone".to_vec(),
                    value: b"apples".to_vec(),
                }],
            },
        ],
    }
}

fn lower(
    p: &Compiled,
    values: &CanonicalValue,
    world: &Snapshot,
    limits: Limits,
) -> Result<Plan, Box<Failure>> {
    lower_membership(
        &p.context,
        &p.core,
        "restock",
        &binding(values, limits),
        world,
    )
}

#[test]
fn full_exchange() {
    let p = build(SOURCE);
    let w = snapshot(&p);
    for value in [b"east", b"west"] {
        let plan = lower(&p, &input(b"fresh", bytes(value)), &w, bounds()).unwrap();
        let old = Reading::Get(Some(b"apples".to_vec()));
        assert_eq!(
            plan.readings,
            vec![
                Reading::Get(None),
                Reading::Get(Some(b"east".to_vec())),
                old.clone(),
                Reading::Get(None),
                old,
                Reading::Iter(w.extents[1].entries.clone())
            ]
        );
        assert_eq!(plan.mutations.len(), 3);
        assert!(plan
            .mutations
            .iter()
            .any(|m| matches!(m,Request::Replace(p,v)
            if Some(p.clone())==w.extents[1].collection.owner_place() && v.value==bytes(value))));
        assert_eq!(plan.aggregates.len(), 1);
        let a = &plan.aggregates[0];
        assert_eq!(a.collection, w.extents[1].collection);
        assert_eq!(
            (a.before, a.added, a.removed, a.after, a.capacity),
            (1, 1, 1, 1, 1)
        );
        assert_eq!(plan.work_used, 37);
        assert_eq!(
            plan.support.iter().map(|s| s.kind).collect::<Vec<_>>(),
            [
                SupportKind::Slot,
                SupportKind::Slot,
                SupportKind::Slot,
                SupportKind::Range,
                SupportKind::Owner,
                SupportKind::Children
            ]
        );
        assert_eq!(
            plan.requirement.features,
            ["membership", "slot", "traversal"]
        );
        assert!(admit_collections_package(&plan.requirement, &[], Some(&echo_offer())).is_err());
        assert!(
            admit_collections_package(&plan.requirement, &[], Some(&plan.requirement)).is_err()
        );
    }
    assert_eq!(snapshot(&p), w);
}

fn omit(source: &str, first: &str, next: &str) -> String {
    let mut s = source.to_owned();
    s.replace_range(source.find(first).unwrap()..source.find(next).unwrap(), "");
    s
}

#[test]
fn point_only_still_requires_membership() {
    let p = build(&omit(SOURCE, "  let entries:", "  let settled:"));
    assert_eq!(
        lower(&p, &normal(), &snapshot(&p), limits())
            .unwrap()
            .requirement
            .features,
        ["membership", "slot"]
    );
    assert_eq!(
        lower_slot_candidate(
            &p.context,
            &p.core,
            "restock",
            &binding(&normal(), limits())
        )
        .unwrap_err()
        .kind(),
        SlotLoweringErrorKind::MembershipRequired
    );
}

#[test]
fn refusal_order() {
    let p = build(SOURCE);
    let w = snapshot(&p);
    let alias = input(b"gone", bytes(b"west"));
    let f = lower(&p, &alias, &w, bounds()).unwrap_err();
    assert_eq!(f.intent, "restock");
    assert_eq!(f.code, F::DuplicateMutation);
    assert!(matches!(f.subject,Subject::Place(ref place) if place.key.value==bytes(b"gone")));
    assert_eq!(f.work_used, 39);
    let exhausted = lower(
        &p,
        &alias,
        &w,
        Limits {
            work: 38,
            ..bounds()
        },
    )
    .unwrap_err();
    assert_eq!(
        (exhausted.code, exhausted.subject, exhausted.work_used),
        (F::WorkExhausted, Subject::Operation, 38)
    );
    let scan = lower(&p, &alias, &w, limits()).unwrap_err();
    assert_eq!(
        (scan.code, scan.subject),
        (
            F::Incomplete,
            Subject::Collection(w.extents[1].collection.clone())
        )
    );
    let over = build(&omit(SOURCE, "  let removed:", "  let freshAgain:"));
    let capacity = lower(&over, &normal(), &w, bounds()).unwrap_err();
    assert_eq!(capacity.intent, "restock");
    assert_eq!(
        (capacity.code, capacity.subject),
        (
            F::Capacity,
            Subject::Collection(w.extents[1].collection.clone())
        )
    );
}

#[test]
fn owner_rules() {
    let removal =
        &SOURCE[SOURCE.find("  let removed:").unwrap()..SOURCE.find("  let freshAgain:").unwrap()];
    let replace =
        &SOURCE[SOURCE.find("  let replaced:").unwrap()..SOURCE.find("  let removed:").unwrap()];
    let without_owner = SOURCE.replace(
        replace,
        &removal
            .replace("gone", "kept")
            .replace("removed", "evicted"),
    );
    let p = build(&without_owner);
    let mut w = snapshot(&p);
    let owner = w.extents[1].collection.owner_place().unwrap();
    let f = lower(&p, &normal(), &w, bounds()).unwrap_err();
    assert_eq!(
        (f.code, f.subject),
        (F::NotEmpty, Subject::Place(owner.clone()))
    );
    w.extents[1].entries.clear();
    w.extents[1].capacity = 0;
    let p = build(&without_owner.replace(removal, ""));
    let f = lower(&p, &normal(), &w, bounds()).unwrap_err();
    assert_eq!(f.code, F::OwnerSurvival);
    assert!(matches!(f.subject,Subject::Place(ref p) if p.key.value==bytes(b"fresh")));
    let add =
        &SOURCE[SOURCE.find("  let added:").unwrap()..SOURCE.find("  let replaced:").unwrap()];
    let p = build(
        &SOURCE
            .replace(
                replace,
                &add.replace("fresh", "kept").replace("added", "created"),
            )
            .replace(removal, ""),
    );
    w.extents[0].entries.clear();
    let f = lower(&p, &normal(), &w, bounds()).unwrap_err();
    assert_eq!((f.code, f.subject), (F::Unavailable, Subject::Place(owner)));
}

#[test]
fn reject_structural_payloads_and_inconsistent_basis() {
    let p = build(SOURCE);
    let mut w = snapshot(&p);
    for value in [shelf(), record(&[("items", shelf())]), bytes(&[0; 257])] {
        assert!(lower(&p, &input(b"fresh", value), &w, bounds()).is_err());
    }
    w.basis.snapshot.push(0);
    assert_eq!(
        lower(&p, &normal(), &w, bounds()).unwrap_err().code,
        F::BasisMismatch
    );
}

#[test]
fn identity_and_failure_maps_are_exact() {
    let mut p = build(SOURCE);
    let mut world = snapshot(&p);
    let plan = lower(&p, &normal(), &world, bounds()).unwrap();
    assert_eq!(
        plan.commit_failures
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["capacity", "duplicateMutation", "ownerSurvival"]
    );
    assert_eq!(plan.operation.intent, "restock");
    assert_eq!(plan.requests.len(), 9);
    world.extents.reverse();
    assert_eq!(lower(&p, &normal(), &world, bounds()).unwrap(), plan);
    let mut malformed = normal();
    if let CanonicalValue::Map(fields) = &mut malformed {
        for (name, value) in fields {
            if *name == CanonicalValue::Text("shelf".into()) {
                *value = CanonicalValue::Array(vec![record(&[
                    ("field", CanonicalValue::Text("shelves".into())),
                    ("key", bytes(b"s1")),
                    ("items", shelf()),
                ])]);
            }
        }
    }
    assert!(lower(&p, &malformed, &world, bounds()).is_err());
    let intent = p.core.intents.get_mut("restock").unwrap();
    for node in &mut intent.body.nodes {
        if let ambyte_syntax::CoreNode::Effect {
            obstruction_map, ..
        } = node
        {
            obstruction_map.remove("capacity");
        }
    }
    assert_eq!(
        lower(&p, &normal(), &world, bounds()).unwrap_err().source,
        Some(SlotLoweringErrorKind::SourceLaw)
    );
}

#[test]
fn canonical_domains_precede_capacity() {
    let p = build(SOURCE);
    let mut world = snapshot(&p);
    let new = Entry {
        key: b"fresh".to_vec(),
        value: b"pine".to_vec(),
    };
    world.extents[1].entries = vec![new.clone()];
    // Both mutations fail. The shorter canonical key "gone" sorts before
    // "fresh", even though its removal was authored second.
    let failure = lower(&p, &normal(), &world, bounds()).unwrap_err();
    assert_eq!(failure.code, F::NotFound);
    assert!(matches!(failure.subject,Subject::Place(ref p) if p.key.value==bytes(b"gone")));
    let mut world = snapshot(&p);
    world.extents[1].entries.push(new);
    world.extents[1].capacity = 2;
    let failure = lower(
        &p,
        &normal(),
        &world,
        Limits {
            scan: 2,
            results: 2,
            ..bounds()
        },
    )
    .unwrap_err();
    assert_eq!(failure.code, F::AlreadyPresent);
    world.extents.pop();
    assert_eq!(
        lower(&p, &normal(), &world, bounds()).unwrap_err().code,
        F::Unavailable
    );
}

#[test]
fn duplicate_key_within_capacity() {
    let p = build(SOURCE);
    let mut w = snapshot(&p);
    let items = &mut w.extents[1];
    items.capacity = 2;
    items.entries.push(items.entries[0].clone());
    let f = lower(&p, &normal(), &w, bounds()).unwrap_err();
    assert_eq!(f.code, F::Unavailable);
    assert_eq!(
        f.source,
        Some(SlotLoweringErrorKind::InvalidTraversalEvidence)
    );
}

#[test]
fn snapshot_refusal_precedence() {
    let p = build(SOURCE);
    let mut w = snapshot(&p);
    let mut duplicate = w.extents[1].clone();
    duplicate.capacity = 2;
    duplicate.entries.push(duplicate.entries[0].clone());
    let mut over_capacity = w.extents[1].clone();
    over_capacity.capacity = u64::MAX;
    let mut malformed = w.extents[0].clone();
    malformed.collection.field.clear();
    let mut too_deep = w.extents[1].clone();
    too_deep.collection.owner = vec![too_deep.collection.owner[0].clone(); 5];
    for (first, second, code, source) in [
        (duplicate.clone(), over_capacity, F::ModelBound, None),
        (malformed.clone(), too_deep, F::ModelBound, None),
        (
            duplicate,
            malformed,
            F::Unavailable,
            Some(SlotLoweringErrorKind::InputMismatch),
        ),
    ] {
        w.extents = vec![first, second];
        for _ in 0..2 {
            let f = lower(&p, &normal(), &w, bounds()).unwrap_err();
            assert_eq!(
                (f.code, f.source, f.subject),
                (code, source, Subject::Operation)
            );
            w.extents.reverse();
        }
    }
}

//! Slot-feature collections artifact codec (issue #494).
//!
//! The oracle is independent of the codec: each expected artifact is built by
//! hand as a `CanonicalValue` tree following `docs/design/collections-wire-v1.md`
//! and encoded with the existing canonical encoder. Digests are recomputed here
//! from the documented preimage with `sha2`.

use amblicit_syntax::canonical::{
    decode_canonical_cbor, encode_canonical_cbor, CanonicalErrorKind, CanonicalValue,
};
use amblicit_syntax::collections_artifact::Outcome;
use amblicit_syntax::collections_artifact::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsArtifactErrorKind,
    CollectionsFeature, Description, FailureCode, Limits, Operation, OutcomeStatus, OwnerComponent,
    Permit, Place, Reading, ReadingStatus, Request, ResourceRef, RootOccurrence, Subject,
    SupportFact, SupportKind, SupportSubject, TypedValue, COLLECTIONS_ARTIFACT_API_VERSION,
    COLLECTIONS_SEMANTICS_ID,
};
use sha2::{Digest, Sha256};

const MAX: usize = 1 << 16;

type Mutation = Box<dyn Fn(&mut CanonicalValue)>;

// ---------- independent hand-built canonical values ----------

fn t(s: &str) -> CanonicalValue {
    CanonicalValue::Text(s.to_owned())
}
fn b(bytes: &[u8]) -> CanonicalValue {
    CanonicalValue::Bytes(bytes.to_vec())
}
fn u(n: u64) -> CanonicalValue {
    CanonicalValue::Integer(i128::from(n))
}
fn arr(items: Vec<CanonicalValue>) -> CanonicalValue {
    CanonicalValue::Array(items)
}
fn map(fields: Vec<(&str, CanonicalValue)>) -> CanonicalValue {
    CanonicalValue::Map(fields.into_iter().map(|(k, v)| (t(k), v)).collect())
}
fn digest_v(fill: u8) -> CanonicalValue {
    arr(vec![t("sha256"), b(&[fill; 32])])
}
fn rref_v(id: &str, fill: u8) -> CanonicalValue {
    map(vec![("id", t(id)), ("digest", digest_v(fill))])
}
fn typed_v(ty: &str, value: CanonicalValue) -> CanonicalValue {
    map(vec![("type", rref_v(ty, 0x07)), ("value", value)])
}
fn root_v() -> CanonicalValue {
    map(vec![
        ("targetProfile", rref_v("echo.profile/test", 0x01)),
        ("world", b(b"w")),
        ("root", b(b"r")),
    ])
}
fn docs_v() -> CanonicalValue {
    // Root collection `docs` in namespace `ns`.
    map(vec![
        ("namespace", rref_v("ns", 0x02)),
        ("root", root_v()),
        ("owner", arr(vec![])),
        ("field", t("docs")),
    ])
}
fn lines_v() -> CanonicalValue {
    // Collection `lines` owned by docs[1].
    map(vec![
        ("namespace", rref_v("ns", 0x02)),
        ("root", root_v()),
        (
            "owner",
            arr(vec![map(vec![
                ("field", t("docs")),
                ("key", typed_v("key", u(1))),
            ])]),
        ),
        ("field", t("lines")),
    ])
}
fn place_v(collection: CanonicalValue, key: u64) -> CanonicalValue {
    map(vec![
        ("collection", collection),
        ("key", typed_v("key", u(key))),
    ])
}
fn basis_v() -> CanonicalValue {
    map(vec![
        ("root", root_v()),
        ("snapshot", b(b"s1")),
        ("evidence", typed_v("evidence", u(9))),
    ])
}
fn op_v() -> CanonicalValue {
    map(vec![
        ("sourceCore", rref_v("core", 0x03)),
        ("intent", t("edit")),
    ])
}
fn limits_v() -> CanonicalValue {
    map(vec![
        ("work", u(64)),
        ("scan", u(8)),
        ("results", u(8)),
        ("requests", u(8)),
        ("ownerDepth", u(4)),
        ("groupDepth", u(4)),
        ("contentNodes", u(0)),
        ("contentLinks", u(0)),
    ])
}
fn fact_v(kind: &str, subject: CanonicalValue) -> CanonicalValue {
    map(vec![
        ("kind", t(kind)),
        ("subject", subject),
        ("evidence", typed_v("evidence", u(1))),
    ])
}
fn envelope_v(features: &[&str], kind: &str, body: CanonicalValue) -> CanonicalValue {
    map(vec![
        ("apiVersion", t("ambyte.collections.artifact/v1")),
        (
            "semantics",
            map(vec![
                ("id", t("ambyte.collections/v1")),
                ("digest", digest_v(0x5a)),
            ]),
        ),
        ("features", arr(features.iter().map(|f| t(f)).collect())),
        ("kind", t(kind)),
        ("body", body),
    ])
}

fn description_v() -> CanonicalValue {
    envelope_v(
        &[],
        "description",
        map(vec![
            (
                "focus",
                map(vec![("kind", t("slot")), ("place", place_v(lines_v(), 3))]),
            ),
            ("permits", arr(vec![t("add"), t("get")])),
            ("limits", limits_v()),
        ]),
    )
}

fn description_body_v() -> CanonicalValue {
    map(vec![
        (
            "focus",
            map(vec![("kind", t("slot")), ("place", place_v(lines_v(), 3))]),
        ),
        ("permits", arr(vec![t("add"), t("get")])),
        ("limits", limits_v()),
    ])
}

/// Absent reading of lines[3] under owner docs[1]: owner and slot support.
fn reading_v() -> CanonicalValue {
    envelope_v(
        &["slot"],
        "reading",
        map(vec![
            ("operation", op_v()),
            ("basis", basis_v()),
            ("description", description_body_v()),
            ("status", map(vec![("kind", t("absent"))])),
            (
                "support",
                arr(vec![
                    fact_v("slot", place_v(lines_v(), 3)),
                    fact_v("owner", place_v(docs_v(), 1)),
                ]),
            ),
            ("workUsed", u(3)),
        ]),
    )
}

/// Candidate: add lines[3] under docs[1].
fn candidate_v() -> CanonicalValue {
    let add = map(vec![
        ("kind", t("add")),
        ("place", place_v(lines_v(), 3)),
        ("value", typed_v("line", t("hello"))),
    ]);
    envelope_v(
        &["slot"],
        "candidate",
        map(vec![
            ("operation", op_v()),
            ("basis", basis_v()),
            ("limits", limits_v()),
            ("requests", arr(vec![add.clone()])),
            (
                "support",
                arr(vec![
                    fact_v("slot", place_v(lines_v(), 3)),
                    fact_v("range", lines_v()),
                    fact_v("owner", place_v(docs_v(), 1)),
                ]),
            ),
            ("mutations", arr(vec![add])),
            ("ensures", arr(vec![])),
            ("workUsed", u(12)),
        ]),
    )
}

/// Refused outcome: capacity on the lines collection.
fn outcome_v() -> CanonicalValue {
    envelope_v(
        &[],
        "outcome",
        map(vec![
            ("operation", op_v()),
            ("basis", basis_v()),
            (
                "status",
                map(vec![
                    ("kind", t("refused")),
                    (
                        "failure",
                        map(vec![
                            ("category", t("domain")),
                            ("code", t("capacity")),
                            (
                                "subject",
                                map(vec![("kind", t("collection")), ("collection", lines_v())]),
                            ),
                        ]),
                    ),
                ]),
            ),
            ("workUsed", u(12)),
        ]),
    )
}

fn enc(value: &CanonicalValue) -> Vec<u8> {
    encode_canonical_cbor(value).expect("hand-built value encodes")
}

fn expected_digest(value: &CanonicalValue) -> [u8; 32] {
    let mut preimage = vec![0x83];
    preimage.extend(enc(&t("edict.digest/v1")));
    preimage.extend(enc(&t("ambyte.collections.artifact/v1")));
    preimage.extend(enc(value));
    Sha256::digest(preimage).into()
}

// ---------- typed construction through the public API ----------

fn rref(id: &str, fill: u8) -> ResourceRef {
    ResourceRef {
        id: id.to_owned(),
        digest: [fill; 32],
    }
}
fn typed(ty: &str, value: CanonicalValue) -> TypedValue {
    TypedValue {
        ty: rref(ty, 0x07),
        value,
    }
}
fn root() -> RootOccurrence {
    RootOccurrence {
        target_profile: rref("echo.profile/test", 0x01),
        world: b"w".to_vec(),
        root: b"r".to_vec(),
    }
}
fn docs() -> Collection {
    Collection {
        namespace: rref("ns", 0x02),
        root: root(),
        owner: vec![],
        field: "docs".to_owned(),
    }
}
fn lines() -> Collection {
    Collection {
        namespace: rref("ns", 0x02),
        root: root(),
        owner: vec![OwnerComponent {
            field: "docs".to_owned(),
            key: typed("key", u(1)),
        }],
        field: "lines".to_owned(),
    }
}
fn place(collection: Collection, key: u64) -> Place {
    Place {
        collection,
        key: typed("key", u(key)),
    }
}
fn basis() -> Basis {
    Basis {
        root: root(),
        snapshot: b"s1".to_vec(),
        evidence: typed("evidence", u(9)),
    }
}
fn op() -> Operation {
    Operation {
        source_core: rref("core", 0x03),
        intent: "edit".to_owned(),
    }
}
fn limits() -> Limits {
    Limits {
        work: 64,
        scan: 8,
        results: 8,
        requests: 8,
        owner_depth: 4,
        group_depth: 4,
        content_nodes: 0,
        content_links: 0,
    }
}
fn fact(kind: SupportKind, subject: SupportSubject) -> SupportFact {
    SupportFact {
        kind,
        subject,
        evidence: typed("evidence", u(1)),
    }
}
fn artifact(features: Vec<CollectionsFeature>, body: ArtifactBody) -> CollectionsArtifact {
    CollectionsArtifact {
        semantics_digest: [0x5a; 32],
        features,
        body,
    }
}
fn description() -> Description {
    Description {
        place: place(lines(), 3),
        permits: vec![Permit::Add, Permit::Get],
        limits: limits(),
    }
}

fn typed_artifacts() -> Vec<(&'static str, CollectionsArtifact, CanonicalValue)> {
    let add = Request::Add(place(lines(), 3), typed("line", t("hello")));
    vec![
        (
            "description",
            artifact(vec![], ArtifactBody::Description(description())),
            description_v(),
        ),
        (
            "reading",
            artifact(
                vec![CollectionsFeature::Slot],
                ArtifactBody::Reading(Reading {
                    operation: op(),
                    basis: basis(),
                    description: description(),
                    status: ReadingStatus::Absent,
                    support: vec![
                        fact(SupportKind::Slot, SupportSubject::Place(place(lines(), 3))),
                        fact(SupportKind::Owner, SupportSubject::Place(place(docs(), 1))),
                    ],
                    work_used: 3,
                }),
            ),
            reading_v(),
        ),
        (
            "candidate",
            artifact(
                vec![CollectionsFeature::Slot],
                ArtifactBody::Candidate(Candidate {
                    operation: op(),
                    basis: basis(),
                    limits: limits(),
                    requests: vec![add.clone()],
                    support: vec![
                        fact(SupportKind::Slot, SupportSubject::Place(place(lines(), 3))),
                        fact(SupportKind::Range, SupportSubject::Collection(lines())),
                        fact(SupportKind::Owner, SupportSubject::Place(place(docs(), 1))),
                    ],
                    mutations: vec![add],
                    work_used: 12,
                }),
            ),
            candidate_v(),
        ),
        (
            "outcome",
            artifact(
                vec![],
                ArtifactBody::Outcome(Outcome {
                    operation: op(),
                    basis: basis(),
                    status: OutcomeStatus::Refused {
                        code: FailureCode::Capacity,
                        subject: Subject::Collection(lines()),
                    },
                    work_used: 12,
                }),
            ),
            outcome_v(),
        ),
    ]
}

// ---------- goldens ----------

#[test]
fn each_slot_body_variant_encodes_to_the_hand_built_canonical_bytes() {
    for (name, typed, value) in typed_artifacts() {
        let bytes = typed.encode().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(bytes, enc(&value), "{name} bytes");
    }
}

#[test]
fn each_slot_body_variant_decodes_from_the_hand_built_bytes() {
    for (name, typed, value) in typed_artifacts() {
        let decoded = CollectionsArtifact::decode(&enc(&value), MAX)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(decoded, typed, "{name} decoded");
    }
}

#[test]
fn each_artifact_digest_uses_the_documented_frame() {
    for (name, typed, value) in typed_artifacts() {
        let digest = typed.digest().unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(*digest.bytes(), expected_digest(&value), "{name} digest");
    }
}

#[test]
fn kinds_cannot_alias_by_dropping_the_discriminator() {
    let digests: Vec<[u8; 32]> = typed_artifacts()
        .iter()
        .map(|(_, a, _)| *a.digest().expect("digest").bytes())
        .collect();
    for (i, left) in digests.iter().enumerate() {
        for right in &digests[i + 1..] {
            assert_ne!(left, right);
        }
    }
}

#[test]
fn present_unavailable_and_admitted_statuses_round_trip() {
    let mut reading = match &typed_artifacts()[1].1.body {
        ArtifactBody::Reading(r) => r.clone(),
        _ => unreachable!(),
    };
    reading.status = ReadingStatus::Present(typed("line", t("hi")));
    let present = artifact(
        vec![CollectionsFeature::Slot],
        ArtifactBody::Reading(reading.clone()),
    );
    let bytes = present.encode().expect("present encodes");
    assert_eq!(
        CollectionsArtifact::decode(&bytes, MAX).expect("decodes"),
        present
    );

    // Owner missing is reported as unavailable naming the owner place, never as absence.
    reading.status = ReadingStatus::Unavailable(Subject::Place(place(docs(), 1)));
    reading.support = vec![fact(
        SupportKind::Owner,
        SupportSubject::Place(place(docs(), 1)),
    )];
    let unavailable = artifact(
        vec![CollectionsFeature::Slot],
        ArtifactBody::Reading(reading),
    );
    let bytes = unavailable.encode().expect("unavailable encodes");
    assert_eq!(
        CollectionsArtifact::decode(&bytes, MAX).expect("decodes"),
        unavailable
    );

    let admitted = artifact(
        vec![],
        ArtifactBody::Outcome(Outcome {
            operation: op(),
            basis: basis(),
            status: OutcomeStatus::Admitted(typed("receipt", u(1))),
            work_used: 12,
        }),
    );
    let bytes = admitted.encode().expect("admitted encodes");
    assert_eq!(
        CollectionsArtifact::decode(&bytes, MAX).expect("decodes"),
        admitted
    );
}

#[test]
fn constants_name_the_ambyte_identifiers() {
    assert_eq!(
        COLLECTIONS_ARTIFACT_API_VERSION,
        "ambyte.collections.artifact/v1"
    );
    assert_eq!(COLLECTIONS_SEMANTICS_ID, "ambyte.collections/v1");
}

// ---------- hostile decoding ----------

fn field_mut<'a>(value: &'a mut CanonicalValue, key: &str) -> &'a mut CanonicalValue {
    let CanonicalValue::Map(entries) = value else {
        panic!("not a map")
    };
    &mut entries
        .iter_mut()
        .find(|(k, _)| *k == t(key))
        .unwrap_or_else(|| panic!("no field {key}"))
        .1
}

fn body_mut(value: &mut CanonicalValue) -> &mut CanonicalValue {
    field_mut(value, "body")
}

fn refuse(value: &CanonicalValue) -> CollectionsArtifactErrorKind {
    CollectionsArtifact::decode(&enc(value), MAX)
        .expect_err("hostile artifact must refuse")
        .kind()
}

#[test]
fn unknown_fields_refuse_at_every_level() {
    let mut top = reading_v();
    let CanonicalValue::Map(entries) = &mut top else {
        unreachable!()
    };
    entries.push((t("extra"), u(0)));
    assert_eq!(refuse(&top), CollectionsArtifactErrorKind::Shape);

    let mut nested = reading_v();
    let CanonicalValue::Map(basis) = field_mut(body_mut(&mut nested), "basis") else {
        unreachable!()
    };
    basis.push((t("extra"), u(0)));
    assert_eq!(refuse(&nested), CollectionsArtifactErrorKind::Shape);

    let mut missing = reading_v();
    let CanonicalValue::Map(body) = body_mut(&mut missing) else {
        unreachable!()
    };
    body.retain(|(k, _)| *k != t("workUsed"));
    assert_eq!(refuse(&missing), CollectionsArtifactErrorKind::Shape);
}

#[test]
fn envelope_contract_failures_use_their_wire_codes() {
    use CollectionsArtifactErrorKind as K;
    let cases: Vec<(K, Mutation)> = vec![
        (
            K::UnsupportedVersion,
            Box::new(|v| *field_mut(v, "apiVersion") = t("ambyte.collections.artifact/v2")),
        ),
        (
            K::UnknownSemantics,
            Box::new(|v| *field_mut(field_mut(v, "semantics"), "id") = t("ambyte.collections/v2")),
        ),
        (
            K::InvalidDigestLength,
            Box::new(|v| {
                *field_mut(field_mut(v, "semantics"), "digest") =
                    arr(vec![t("sha256"), b(&[1; 31])]);
            }),
        ),
        (
            K::InvalidDigestLength,
            Box::new(|v| {
                *field_mut(field_mut(v, "semantics"), "digest") =
                    arr(vec![t("sha512"), b(&[1; 32])]);
            }),
        ),
        (
            K::TooManyFeatures,
            Box::new(|v| {
                *field_mut(v, "features") =
                    arr(vec![t("content"), t("slot"), t("slot"), t("traversal")]);
            }),
        ),
        (
            K::UnknownFeature,
            Box::new(|v| *field_mut(v, "features") = arr(vec![t("slot"), t("zz")])),
        ),
        (
            K::NonCanonicalFeatures,
            Box::new(|v| *field_mut(v, "features") = arr(vec![t("slot"), t("content")])),
        ),
        (
            K::NonCanonicalFeatures,
            Box::new(|v| *field_mut(v, "features") = arr(vec![t("slot"), t("slot")])),
        ),
        (
            K::TraversalNeedsSlot,
            Box::new(|v| *field_mut(v, "features") = arr(vec![t("traversal")])),
        ),
        (
            K::UnknownKind,
            Box::new(|v| *field_mut(v, "kind") = t("receipt")),
        ),
    ];
    for (expected, mutate) in cases {
        let mut value = reading_v();
        mutate(&mut value);
        assert_eq!(refuse(&value), expected);
    }
}

#[test]
fn this_codec_refuses_traversal_and_content_bodies_explicitly() {
    let mut value = candidate_v();
    *field_mut(&mut value, "features") = arr(vec![t("content"), t("slot")]);
    assert_eq!(
        refuse(&value),
        CollectionsArtifactErrorKind::UnsupportedFeature
    );

    let mut focus = description_v();
    *field_mut(body_mut(&mut focus), "focus") =
        map(vec![("kind", t("entries")), ("collection", lines_v())]);
    assert_eq!(
        refuse(&focus),
        CollectionsArtifactErrorKind::UnsupportedFeature
    );
}

#[test]
fn slot_use_without_the_slot_feature_refuses() {
    let mut value = candidate_v();
    *field_mut(&mut value, "features") = arr(vec![]);
    assert_eq!(
        refuse(&value),
        CollectionsArtifactErrorKind::UndeclaredFeature
    );
    let mut reading = reading_v();
    *field_mut(&mut reading, "features") = arr(vec![]);
    assert_eq!(
        refuse(&reading),
        CollectionsArtifactErrorKind::UndeclaredFeature
    );
}

#[test]
fn support_must_be_sorted_unique_and_complete() {
    let mut unsorted = candidate_v();
    let CanonicalValue::Array(support) = field_mut(body_mut(&mut unsorted), "support") else {
        unreachable!()
    };
    support.swap(0, 1);
    assert_eq!(refuse(&unsorted), CollectionsArtifactErrorKind::Unordered);

    let mut duplicate = candidate_v();
    let CanonicalValue::Array(support) = field_mut(body_mut(&mut duplicate), "support") else {
        unreachable!()
    };
    support.insert(1, support[0].clone());
    assert_eq!(refuse(&duplicate), CollectionsArtifactErrorKind::Unordered);

    // The add omits its range observation: support no longer covers the request.
    let mut incomplete = candidate_v();
    let CanonicalValue::Array(support) = field_mut(body_mut(&mut incomplete), "support") else {
        unreachable!()
    };
    support.remove(1);
    assert_eq!(
        refuse(&incomplete),
        CollectionsArtifactErrorKind::SupportMismatch
    );

    // An absent reading without its owner observation is not established absence.
    let mut absent = reading_v();
    let CanonicalValue::Array(support) = field_mut(body_mut(&mut absent), "support") else {
        unreachable!()
    };
    support.pop();
    assert_eq!(
        refuse(&absent),
        CollectionsArtifactErrorKind::SupportMismatch
    );
}

#[test]
fn canonical_aliases_refuse_even_with_identical_values() {
    let mut value = candidate_v();
    let body = body_mut(&mut value);
    let CanonicalValue::Array(requests) = field_mut(body, "requests") else {
        unreachable!()
    };
    let add = requests[0].clone();
    requests.push(add);
    assert_eq!(
        refuse(&value),
        CollectionsArtifactErrorKind::DuplicateMutation
    );

    // An alias hidden in a nested group is still one place.
    let mut grouped = candidate_v();
    let body = body_mut(&mut grouped);
    let CanonicalValue::Array(requests) = field_mut(body, "requests") else {
        unreachable!()
    };
    let replace = map(vec![
        ("kind", t("replace")),
        ("place", place_v(lines_v(), 3)),
        ("value", typed_v("line", t("x"))),
    ]);
    requests.push(map(vec![
        ("kind", t("group")),
        ("requests", arr(vec![replace])),
    ]));
    assert_eq!(
        refuse(&grouped),
        CollectionsArtifactErrorKind::DuplicateMutation
    );
}

#[test]
fn mutations_must_be_the_normalized_requests() {
    let mut value = candidate_v();
    *field_mut(body_mut(&mut value), "mutations") = arr(vec![]);
    assert_eq!(
        refuse(&value),
        CollectionsArtifactErrorKind::MutationsMismatch
    );
}

#[test]
fn places_outside_the_basis_root_refuse() {
    let mut value = candidate_v();
    let CanonicalValue::Map(basis) = field_mut(body_mut(&mut value), "basis") else {
        unreachable!()
    };
    let root = &mut basis.iter_mut().find(|(k, _)| *k == t("root")).unwrap().1;
    *field_mut(root, "root") = b(b"other");
    assert_eq!(refuse(&value), CollectionsArtifactErrorKind::ForeignRoot);
}

#[test]
fn failure_codes_are_closed_and_bound_to_their_category() {
    let mut unknown = outcome_v();
    let status = field_mut(body_mut(&mut unknown), "status");
    *field_mut(field_mut(status, "failure"), "code") = t("tooBig");
    assert_eq!(
        refuse(&unknown),
        CollectionsArtifactErrorKind::UnknownFailureCode
    );

    let mut mismatched = outcome_v();
    let status = field_mut(body_mut(&mut mismatched), "status");
    *field_mut(field_mut(status, "failure"), "category") = t("integrity");
    assert_eq!(
        refuse(&mismatched),
        CollectionsArtifactErrorKind::FailureCategoryMismatch
    );
}

#[test]
fn bounds_are_checked_against_the_declared_limits() {
    let mut deep = candidate_v();
    *field_mut(field_mut(body_mut(&mut deep), "limits"), "ownerDepth") = u(0);
    assert_eq!(refuse(&deep), CollectionsArtifactErrorKind::BoundExceeded);

    let mut overworked = candidate_v();
    *field_mut(body_mut(&mut overworked), "workUsed") = u(65);
    assert_eq!(
        refuse(&overworked),
        CollectionsArtifactErrorKind::BoundExceeded
    );

    let mut negative = candidate_v();
    *field_mut(body_mut(&mut negative), "workUsed") = CanonicalValue::Integer(-1);
    assert_eq!(refuse(&negative), CollectionsArtifactErrorKind::Shape);

    let mut empty_world = reading_v();
    let basis = field_mut(body_mut(&mut empty_world), "basis");
    *field_mut(basis, "snapshot") = b(b"");
    assert_eq!(refuse(&empty_world), CollectionsArtifactErrorKind::Shape);
}

#[test]
fn oversized_and_noncanonical_bytes_refuse_before_decoding() {
    let bytes = enc(&reading_v());
    let err = CollectionsArtifact::decode(&bytes, bytes.len() - 1).expect_err("too large");
    assert_eq!(err.kind(), CollectionsArtifactErrorKind::TooLarge);

    let mut trailing = bytes.clone();
    trailing.push(0);
    let err = CollectionsArtifact::decode(&trailing, MAX).expect_err("trailing");
    assert_eq!(
        err.kind(),
        CollectionsArtifactErrorKind::Canonical(CanonicalErrorKind::TrailingData)
    );

    // A non-minimal integer width (0x18 0x03 instead of 0x03) for workUsed.
    let canonical = decode_canonical_cbor(&bytes).expect("canonical");
    assert_eq!(enc(&canonical), bytes);
    let position = bytes
        .windows(9)
        .position(|w| w == b"\x68workUsed")
        .expect("workUsed key present");
    let mut widened = bytes[..position + 9].to_vec();
    widened.extend([0x18, 0x03]);
    widened.extend(&bytes[position + 10..]);
    let err = CollectionsArtifact::decode(&widened, MAX).expect_err("non-minimal");
    assert_eq!(
        err.kind(),
        CollectionsArtifactErrorKind::Canonical(CanonicalErrorKind::NonCanonical)
    );
}

#[test]
fn encoding_refuses_an_invalid_typed_artifact() {
    let (_, mut candidate, _) = typed_artifacts().remove(2);
    candidate.features = vec![];
    assert_eq!(
        candidate.encode().expect_err("undeclared").kind(),
        CollectionsArtifactErrorKind::UndeclaredFeature
    );
}

#[test]
#[ignore = "prints the pinned vectors; run by hand to regenerate"]
fn print_pinned_vectors() {
    for (name, typed, _) in typed_artifacts() {
        let bytes = typed.encode().expect("encodes");
        let hex = bytes.iter().fold(String::new(), |mut out, b| {
            use std::fmt::Write as _;
            let _ = write!(out, "{b:02x}");
            out
        });
        println!("{name} {hex} {}", typed.digest().expect("digest"));
    }
}

#[test]
fn an_unknown_version_with_other_fields_still_reports_the_version() {
    let mut value = reading_v();
    *field_mut(&mut value, "apiVersion") = t("ambyte.collections.artifact/v2");
    let CanonicalValue::Map(entries) = &mut value else {
        unreachable!()
    };
    entries.push((t("v2Field"), u(1)));
    assert_eq!(
        refuse(&value),
        CollectionsArtifactErrorKind::UnsupportedVersion
    );

    let mut semantics = reading_v();
    *field_mut(field_mut(&mut semantics, "semantics"), "id") = t("ambyte.collections/v2");
    let CanonicalValue::Map(entries) = &mut semantics else {
        unreachable!()
    };
    entries.push((t("v2Field"), u(1)));
    assert_eq!(
        refuse(&semantics),
        CollectionsArtifactErrorKind::UnknownSemantics
    );
}

#[test]
fn a_non_text_feature_is_an_unknown_feature() {
    let mut value = reading_v();
    *field_mut(&mut value, "features") = arr(vec![u(1)]);
    assert_eq!(refuse(&value), CollectionsArtifactErrorKind::UnknownFeature);
}

/// Literal bytes and digests: a change to the canonical encoder or map order fails here.
#[test]
fn each_slot_body_variant_matches_its_pinned_vector() {
    let pinned = include_str!("../../../fixtures/collections/slot-artifact-vectors.txt");
    let vectors: Vec<(&str, &str, &str)> = pinned
        .lines()
        .filter(|line| !line.starts_with('#') && !line.is_empty())
        .map(|line| {
            let mut parts = line.split(' ');
            (
                parts.next().expect("name"),
                parts.next().expect("hex"),
                parts.next().expect("digest"),
            )
        })
        .collect();
    let artifacts = typed_artifacts();
    assert_eq!(vectors.len(), artifacts.len());
    for ((name, typed, _), (pinned_name, hex, digest)) in artifacts.iter().zip(vectors) {
        assert_eq!(*name, pinned_name);
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex"))
            .collect();
        assert_eq!(typed.encode().expect("encodes"), bytes, "{name} bytes");
        assert_eq!(
            &CollectionsArtifact::decode(&bytes, MAX).expect("decodes"),
            typed,
            "{name} decoded"
        );
        assert_eq!(
            typed.digest().expect("digest").to_string(),
            digest,
            "{name} digest"
        );
    }
}

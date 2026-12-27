//! This module owns canonical projection of a capability-checked traversal.
use super::{
    basis, collection, digest, limits, operation, place, record, support, text, typed, uint,
    CanonicalValue as V, ResourceRef, SupportKind, TypedValue, COLLECTIONS_ARTIFACT_API_VERSION,
    COLLECTIONS_SEMANTICS_ID,
};
use crate::canonical::{encode_canonical_cbor, CanonicalError};
use crate::collections_lowering::traversal::{Traversal, TraversalArtifacts};

fn envelope(plan: &Traversal, kind: &str, body: V) -> V {
    record(vec![
        ("apiVersion", text(COLLECTIONS_ARTIFACT_API_VERSION)),
        (
            "semantics",
            record(vec![
                ("id", text(COLLECTIONS_SEMANTICS_ID)),
                ("digest", digest(&plan.collection().namespace.digest)),
            ]),
        ),
        (
            "features",
            V::Array(
                plan.requirement()
                    .features
                    .iter()
                    .map(|f| text(f))
                    .collect(),
            ),
        ),
        ("kind", text(kind)),
        ("body", body),
    ])
}

fn reading(plan: &Traversal) -> V {
    let ns = &plan.collection().namespace;
    let component = |name: &str, bytes: &[u8]| {
        typed(&TypedValue {
            ty: ResourceRef {
                id: format!("{}.{name}", ns.id),
                digest: ns.digest,
            },
            value: V::Bytes(bytes.to_vec()),
        })
    };
    let entries = plan
        .entries()
        .iter()
        .map(|e| {
            record(vec![
                ("key", component("Key", &e.key)),
                ("value", component("Payload", &e.value)),
            ])
        })
        .collect();
    let focus = record(vec![
        ("kind", text("entries")),
        ("collection", collection(plan.collection())),
    ]);
    let description = record(vec![
        ("focus", focus),
        ("permits", V::Array(vec![text("iter")])),
        ("limits", limits(&plan.limits())),
    ]);
    let status = record(vec![
        ("kind", text("entries")),
        ("entries", V::Array(entries)),
    ]);
    // Children are observed by removal only. They sort last in candidate support.
    let count = plan
        .support()
        .partition_point(|f| f.kind < SupportKind::Children);
    record(vec![
        ("operation", operation(plan.operation())),
        ("basis", basis(plan.basis())),
        ("description", description),
        ("status", status),
        ("support", support(&plan.support()[..count])),
        ("workUsed", uint(plan.reading_work())),
    ])
}

fn candidate(plan: &Traversal) -> V {
    let predicate = match plan.equal() {
        None => record(vec![("kind", text("all"))]),
        Some(value) => record(vec![("kind", text("equal")), ("value", typed(value))]),
    };
    let mut requests = vec![record(vec![
        ("kind", text("iter")),
        ("collection", collection(plan.collection())),
        ("predicate", predicate),
    ])];
    let mutations = plan
        .removals()
        .iter()
        .map(|p| record(vec![("kind", text("remove")), ("place", place(p))]))
        .collect::<Vec<_>>();
    requests.extend_from_slice(&mutations);
    record(vec![
        ("operation", operation(plan.operation())),
        ("basis", basis(plan.basis())),
        ("limits", limits(&plan.limits())),
        ("requests", V::Array(requests)),
        ("support", support(plan.support())),
        ("mutations", V::Array(mutations)),
        ("ensures", V::Array(vec![])),
        ("workUsed", uint(plan.work_used())),
    ])
}

pub(crate) fn encode_traversal(plan: &Traversal) -> Result<TraversalArtifacts, CanonicalError> {
    Ok(TraversalArtifacts {
        reading: encode_canonical_cbor(&envelope(plan, "reading", reading(plan)))?,
        candidate: encode_canonical_cbor(&envelope(plan, "candidate", candidate(plan)))?,
    })
}

//! This module owns the projection of typed collections artifacts to canonical values.

mod traversal;
pub(crate) use traversal::encode_traversal;

use super::model::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsFeature,
    Description, Limits, Operation, Outcome, OutcomeStatus, Permit, Place, Reading, ReadingStatus,
    Request, ResourceRef, RootOccurrence, Subject, SupportFact, SupportKey, SupportKind,
    SupportSubject, TypedValue, FAILURE_CATEGORIES, FAILURE_CODES,
};
use super::{COLLECTIONS_ARTIFACT_API_VERSION, COLLECTIONS_SEMANTICS_ID};
use crate::canonical::CanonicalValue;

fn text(value: &str) -> CanonicalValue {
    CanonicalValue::Text(value.to_owned())
}

fn uint(value: u64) -> CanonicalValue {
    CanonicalValue::Integer(i128::from(value))
}

fn record(fields: Vec<(&str, CanonicalValue)>) -> CanonicalValue {
    CanonicalValue::Map(fields.into_iter().map(|(k, v)| (text(k), v)).collect())
}

pub(super) fn digest(bytes: &[u8; 32]) -> CanonicalValue {
    CanonicalValue::Array(vec![text("sha256"), CanonicalValue::Bytes(bytes.to_vec())])
}

pub(super) fn resource(value: &ResourceRef) -> CanonicalValue {
    record(vec![
        ("id", text(&value.id)),
        ("digest", digest(&value.digest)),
    ])
}

pub(super) fn typed(value: &TypedValue) -> CanonicalValue {
    record(vec![
        ("type", resource(&value.ty)),
        ("value", value.value.clone()),
    ])
}

pub(super) fn root(value: &RootOccurrence) -> CanonicalValue {
    record(vec![
        ("targetProfile", resource(&value.target_profile)),
        ("world", CanonicalValue::Bytes(value.world.clone())),
        ("root", CanonicalValue::Bytes(value.root.clone())),
    ])
}

fn collection(value: &Collection) -> CanonicalValue {
    let owner = value
        .owner
        .iter()
        .map(|c| record(vec![("field", text(&c.field)), ("key", typed(&c.key))]))
        .collect();
    record(vec![
        ("namespace", resource(&value.namespace)),
        ("root", root(&value.root)),
        ("owner", CanonicalValue::Array(owner)),
        ("field", text(&value.field)),
    ])
}

fn place(value: &Place) -> CanonicalValue {
    record(vec![
        ("collection", collection(&value.collection)),
        ("key", typed(&value.key)),
    ])
}

fn basis(value: &Basis) -> CanonicalValue {
    record(vec![
        ("root", root(&value.root)),
        ("snapshot", CanonicalValue::Bytes(value.snapshot.clone())),
        ("evidence", typed(&value.evidence)),
    ])
}

fn operation(value: &Operation) -> CanonicalValue {
    record(vec![
        ("sourceCore", resource(&value.source_core)),
        ("intent", text(&value.intent)),
    ])
}

fn limits(value: &Limits) -> CanonicalValue {
    record(vec![
        ("work", uint(value.work)),
        ("scan", uint(value.scan)),
        ("results", uint(value.results)),
        ("requests", uint(value.requests)),
        ("ownerDepth", uint(value.owner_depth)),
        ("groupDepth", uint(value.group_depth)),
        ("contentNodes", uint(value.content_nodes)),
        ("contentLinks", uint(value.content_links)),
    ])
}

pub(super) const fn support_kind_name(kind: SupportKind) -> &'static str {
    match kind {
        SupportKind::Slot => "slot",
        SupportKind::Range => "range",
        SupportKind::Owner => "owner",
        SupportKind::Children => "children",
    }
}

fn support_subject(value: &SupportSubject) -> CanonicalValue {
    match value {
        SupportSubject::Place(p) => place(p),
        SupportSubject::Collection(c) => collection(c),
    }
}

fn support_key(value: &SupportKey) -> CanonicalValue {
    record(vec![
        ("kind", text(support_kind_name(value.kind))),
        ("subject", support_subject(&value.subject)),
    ])
}

fn support(values: &[SupportFact]) -> CanonicalValue {
    CanonicalValue::Array(
        values
            .iter()
            .map(|f| {
                record(vec![
                    ("kind", text(support_kind_name(f.kind))),
                    ("subject", support_subject(&f.subject)),
                    ("evidence", typed(&f.evidence)),
                ])
            })
            .collect(),
    )
}

fn subject(value: &Subject) -> CanonicalValue {
    match value {
        Subject::Operation => record(vec![("kind", text("operation"))]),
        Subject::Place(p) => record(vec![("kind", text("place")), ("place", place(p))]),
        Subject::Collection(c) => record(vec![
            ("kind", text("collection")),
            ("collection", collection(c)),
        ]),
        Subject::Support(k) => record(vec![
            ("kind", text("support")),
            ("supportKey", support_key(k)),
        ]),
    }
}

const fn permit_name(permit: Permit) -> &'static str {
    match permit {
        Permit::Add => "add",
        Permit::Get => "get",
        Permit::Remove => "remove",
        Permit::Replace => "replace",
    }
}

fn description(value: &Description) -> CanonicalValue {
    record(vec![
        (
            "focus",
            record(vec![("kind", text("slot")), ("place", place(&value.place))]),
        ),
        (
            "permits",
            CanonicalValue::Array(
                value
                    .permits
                    .iter()
                    .map(|p| text(permit_name(*p)))
                    .collect(),
            ),
        ),
        ("limits", limits(&value.limits)),
    ])
}

fn request(value: &Request) -> CanonicalValue {
    match value {
        Request::Group(children) => record(vec![
            ("kind", text("group")),
            (
                "requests",
                CanonicalValue::Array(children.iter().map(request).collect()),
            ),
        ]),
        Request::Get(p) => record(vec![("kind", text("get")), ("place", place(p))]),
        Request::Remove(p) => record(vec![("kind", text("remove")), ("place", place(p))]),
        Request::Add(p, v) => record(vec![
            ("kind", text("add")),
            ("place", place(p)),
            ("value", typed(v)),
        ]),
        Request::Replace(p, v) => record(vec![
            ("kind", text("replace")),
            ("place", place(p)),
            ("value", typed(v)),
        ]),
    }
}

fn reading(value: &Reading) -> CanonicalValue {
    let status = match &value.status {
        ReadingStatus::Present(v) => record(vec![("kind", text("present")), ("value", typed(v))]),
        ReadingStatus::Absent => record(vec![("kind", text("absent"))]),
        ReadingStatus::Unavailable(s) => {
            record(vec![("kind", text("unavailable")), ("subject", subject(s))])
        }
        ReadingStatus::Incomplete(s) => {
            record(vec![("kind", text("incomplete")), ("subject", subject(s))])
        }
    };
    record(vec![
        ("operation", operation(&value.operation)),
        ("basis", basis(&value.basis)),
        ("description", description(&value.description)),
        ("status", status),
        ("support", support(&value.support)),
        ("workUsed", uint(value.work_used)),
    ])
}

fn candidate(value: &Candidate) -> CanonicalValue {
    record(vec![
        ("operation", operation(&value.operation)),
        ("basis", basis(&value.basis)),
        ("limits", limits(&value.limits)),
        (
            "requests",
            CanonicalValue::Array(value.requests.iter().map(request).collect()),
        ),
        ("support", support(&value.support)),
        (
            "mutations",
            CanonicalValue::Array(value.mutations.iter().map(request).collect()),
        ),
        ("ensures", CanonicalValue::Array(vec![])),
        ("workUsed", uint(value.work_used)),
    ])
}

fn outcome(value: &Outcome) -> CanonicalValue {
    let status = match &value.status {
        OutcomeStatus::Admitted(receipt) => record(vec![
            ("kind", text("admitted")),
            ("receipt", typed(receipt)),
        ]),
        OutcomeStatus::Refused { code, subject: s } => {
            let category = code.category();
            let code_name = FAILURE_CODES
                .iter()
                .find(|(c, _, _)| c == code)
                .map_or("", |(_, name, _)| name);
            let category_name = FAILURE_CATEGORIES
                .iter()
                .find(|(c, _)| *c == category)
                .map_or("", |(_, name)| name);
            record(vec![
                ("kind", text("refused")),
                (
                    "failure",
                    record(vec![
                        ("category", text(category_name)),
                        ("code", text(code_name)),
                        ("subject", subject(s)),
                    ]),
                ),
            ])
        }
    };
    record(vec![
        ("operation", operation(&value.operation)),
        ("basis", basis(&value.basis)),
        ("status", status),
        ("workUsed", uint(value.work_used)),
    ])
}

pub(super) const fn feature_name(feature: CollectionsFeature) -> &'static str {
    match feature {
        CollectionsFeature::Content => "content",
        CollectionsFeature::Membership => "membership",
        CollectionsFeature::Slot => "slot",
        CollectionsFeature::Traversal => "traversal",
    }
}

/// Project a typed artifact to its canonical value. Callers validate first.
pub(super) fn artifact(value: &CollectionsArtifact) -> CanonicalValue {
    let (kind, body) = match &value.body {
        ArtifactBody::Description(d) => ("description", description(d)),
        ArtifactBody::Reading(r) => ("reading", reading(r)),
        ArtifactBody::Candidate(c) => ("candidate", candidate(c)),
        ArtifactBody::Outcome(o) => ("outcome", outcome(o)),
    };
    record(vec![
        ("apiVersion", text(COLLECTIONS_ARTIFACT_API_VERSION)),
        (
            "semantics",
            record(vec![
                ("id", text(COLLECTIONS_SEMANTICS_ID)),
                ("digest", digest(&value.semantics_digest)),
            ]),
        ),
        (
            "features",
            CanonicalValue::Array(
                value
                    .features
                    .iter()
                    .map(|f| text(feature_name(*f)))
                    .collect(),
            ),
        ),
        ("kind", text(kind)),
        ("body", body),
    ])
}

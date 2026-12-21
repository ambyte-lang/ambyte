//! This module owns parsing canonical values into typed collections artifacts.
//!
//! Parsing checks closed record shapes, the envelope's contract order, and
//! value ranges. Cross-field rules live in `validate`.

use super::encode::feature_name;
use super::error::{CollectionsArtifactError, CollectionsArtifactErrorKind as Kind};
use super::model::{
    ArtifactBody, Basis, Candidate, Collection, CollectionsArtifact, CollectionsFeature,
    Description, Limits, Operation, Outcome, OutcomeStatus, OwnerComponent, Permit, Place, Reading,
    ReadingStatus, Request, ResourceRef, RootOccurrence, Subject, SupportFact, SupportKey,
    SupportKind, SupportSubject, TypedValue, FAILURE_CATEGORIES, FAILURE_CODES,
};
use super::{COLLECTIONS_ARTIFACT_API_VERSION, COLLECTIONS_SEMANTICS_ID};
use crate::canonical::CanonicalValue;

type Result<T> = std::result::Result<T, CollectionsArtifactError>;

fn shape(detail: impl Into<String>) -> CollectionsArtifactError {
    CollectionsArtifactError::new(Kind::Shape, detail)
}

/// A closed record: every listed field must be present and no other may appear.
struct Record<'a> {
    name: &'static str,
    entries: &'a [(CanonicalValue, CanonicalValue)],
}

impl<'a> Record<'a> {
    fn open(value: &'a CanonicalValue, name: &'static str, fields: &[&str]) -> Result<Self> {
        let CanonicalValue::Map(entries) = value else {
            return Err(shape(format!("{name} is not a map")));
        };
        for (key, _) in entries {
            let known = matches!(key, CanonicalValue::Text(k) if fields.contains(&k.as_str()));
            if !known {
                return Err(shape(format!("{name} has an unknown field")));
            }
        }
        if entries.len() != fields.len() {
            return Err(shape(format!("{name} is missing a field")));
        }
        Ok(Self { name, entries })
    }

    fn field(&self, key: &str) -> Result<&'a CanonicalValue> {
        self.entries
            .iter()
            .find(|(k, _)| matches!(k, CanonicalValue::Text(t) if t == key))
            .map(|(_, v)| v)
            .ok_or_else(|| shape(format!("{} is missing {key}", self.name)))
    }

    fn text(&self, key: &str) -> Result<&'a str> {
        nonempty_text(self.field(key)?, key)
    }
}

/// One field of a map, without checking the map's other fields.
fn lookup<'a>(value: &'a CanonicalValue, key: &str) -> Option<&'a CanonicalValue> {
    let CanonicalValue::Map(entries) = value else {
        return None;
    };
    entries
        .iter()
        .find(|(k, _)| matches!(k, CanonicalValue::Text(t) if t == key))
        .map(|(_, v)| v)
}

/// The `kind` discriminator of a variant record, read before its closed shape.
fn variant_kind(value: &CanonicalValue, name: &str) -> Result<String> {
    let CanonicalValue::Map(entries) = value else {
        return Err(shape(format!("{name} is not a map")));
    };
    entries
        .iter()
        .find(|(k, _)| matches!(k, CanonicalValue::Text(t) if t == "kind"))
        .and_then(|(_, v)| match v {
            CanonicalValue::Text(t) => Some(t.clone()),
            _ => None,
        })
        .ok_or_else(|| shape(format!("{name} has no text kind")))
}

fn nonempty_text<'a>(value: &'a CanonicalValue, what: &str) -> Result<&'a str> {
    match value {
        CanonicalValue::Text(t) if !t.is_empty() => Ok(t),
        _ => Err(shape(format!("{what} is not nonempty text"))),
    }
}

fn nonempty_bytes(value: &CanonicalValue, what: &str) -> Result<Vec<u8>> {
    match value {
        CanonicalValue::Bytes(b) if !b.is_empty() => Ok(b.clone()),
        _ => Err(shape(format!("{what} is not nonempty bytes"))),
    }
}

fn uint(value: &CanonicalValue, what: &str) -> Result<u64> {
    match value {
        CanonicalValue::Integer(n) => {
            u64::try_from(*n).map_err(|_| shape(format!("{what} is not a uint")))
        }
        _ => Err(shape(format!("{what} is not a uint"))),
    }
}

fn array<'a>(value: &'a CanonicalValue, what: &str) -> Result<&'a [CanonicalValue]> {
    match value {
        CanonicalValue::Array(items) => Ok(items),
        _ => Err(shape(format!("{what} is not an array"))),
    }
}

fn digest(value: &CanonicalValue) -> Result<[u8; 32]> {
    let invalid = || {
        CollectionsArtifactError::new(
            Kind::InvalidDigestLength,
            "digest is not [\"sha256\", bytes32]",
        )
    };
    match value {
        CanonicalValue::Array(items) => match items.as_slice() {
            [CanonicalValue::Text(alg), CanonicalValue::Bytes(bytes)] if alg == "sha256" => {
                <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| invalid())
            }
            _ => Err(invalid()),
        },
        _ => Err(invalid()),
    }
}

fn resource(value: &CanonicalValue) -> Result<ResourceRef> {
    let r = Record::open(value, "resource-ref", &["id", "digest"])?;
    Ok(ResourceRef {
        id: r.text("id")?.to_owned(),
        digest: digest(r.field("digest")?)?,
    })
}

fn typed(value: &CanonicalValue) -> Result<TypedValue> {
    let r = Record::open(value, "typed-value", &["type", "value"])?;
    Ok(TypedValue {
        ty: resource(r.field("type")?)?,
        value: r.field("value")?.clone(),
    })
}

fn root(value: &CanonicalValue) -> Result<RootOccurrence> {
    let r = Record::open(
        value,
        "root occurrence",
        &["targetProfile", "world", "root"],
    )?;
    Ok(RootOccurrence {
        target_profile: resource(r.field("targetProfile")?)?,
        world: nonempty_bytes(r.field("world")?, "world")?,
        root: nonempty_bytes(r.field("root")?, "root")?,
    })
}

fn collection(value: &CanonicalValue) -> Result<Collection> {
    let r = Record::open(
        value,
        "collection",
        &["namespace", "root", "owner", "field"],
    )?;
    let mut owner = Vec::new();
    for component in array(r.field("owner")?, "owner")? {
        let c = Record::open(component, "owner component", &["field", "key"])?;
        owner.push(OwnerComponent {
            field: c.text("field")?.to_owned(),
            key: typed(c.field("key")?)?,
        });
    }
    Ok(Collection {
        namespace: resource(r.field("namespace")?)?,
        root: root(r.field("root")?)?,
        owner,
        field: r.text("field")?.to_owned(),
    })
}

fn place(value: &CanonicalValue) -> Result<Place> {
    let r = Record::open(value, "place", &["collection", "key"])?;
    Ok(Place {
        collection: collection(r.field("collection")?)?,
        key: typed(r.field("key")?)?,
    })
}

fn basis(value: &CanonicalValue) -> Result<Basis> {
    let r = Record::open(value, "basis", &["root", "snapshot", "evidence"])?;
    Ok(Basis {
        root: root(r.field("root")?)?,
        snapshot: nonempty_bytes(r.field("snapshot")?, "snapshot")?,
        evidence: typed(r.field("evidence")?)?,
    })
}

fn operation(value: &CanonicalValue) -> Result<Operation> {
    let r = Record::open(value, "operation", &["sourceCore", "intent"])?;
    Ok(Operation {
        source_core: resource(r.field("sourceCore")?)?,
        intent: r.text("intent")?.to_owned(),
    })
}

fn limits(value: &CanonicalValue) -> Result<Limits> {
    let names = [
        "work",
        "scan",
        "results",
        "requests",
        "ownerDepth",
        "groupDepth",
        "contentNodes",
        "contentLinks",
    ];
    let r = Record::open(value, "limits", &names)?;
    let get = |name: &str| uint(r.field(name)?, name);
    Ok(Limits {
        work: get("work")?,
        scan: get("scan")?,
        results: get("results")?,
        requests: get("requests")?,
        owner_depth: get("ownerDepth")?,
        group_depth: get("groupDepth")?,
        content_nodes: get("contentNodes")?,
        content_links: get("contentLinks")?,
    })
}

fn support_kind(value: &CanonicalValue) -> Result<SupportKind> {
    match nonempty_text(value, "support kind")? {
        "slot" => Ok(SupportKind::Slot),
        "range" => Ok(SupportKind::Range),
        "owner" => Ok(SupportKind::Owner),
        "children" => Ok(SupportKind::Children),
        _ => Err(shape("unknown support kind")),
    }
}

fn support_subject(kind: SupportKind, value: &CanonicalValue) -> Result<SupportSubject> {
    if kind == SupportKind::Range {
        Ok(SupportSubject::Collection(collection(value)?))
    } else {
        Ok(SupportSubject::Place(place(value)?))
    }
}

fn support(value: &CanonicalValue) -> Result<Vec<SupportFact>> {
    let mut facts = Vec::new();
    for item in array(value, "support")? {
        let r = Record::open(item, "support fact", &["kind", "subject", "evidence"])?;
        let kind = support_kind(r.field("kind")?)?;
        facts.push(SupportFact {
            kind,
            subject: support_subject(kind, r.field("subject")?)?,
            evidence: typed(r.field("evidence")?)?,
        });
    }
    Ok(facts)
}

fn subject(value: &CanonicalValue) -> Result<Subject> {
    match variant_kind(value, "subject")?.as_str() {
        "operation" => {
            Record::open(value, "subject", &["kind"])?;
            Ok(Subject::Operation)
        }
        "place" => {
            let r = Record::open(value, "subject", &["kind", "place"])?;
            Ok(Subject::Place(place(r.field("place")?)?))
        }
        "collection" => {
            let r = Record::open(value, "subject", &["kind", "collection"])?;
            Ok(Subject::Collection(collection(r.field("collection")?)?))
        }
        "support" => {
            let r = Record::open(value, "subject", &["kind", "supportKey"])?;
            let k = Record::open(r.field("supportKey")?, "support key", &["kind", "subject"])?;
            let kind = support_kind(k.field("kind")?)?;
            Ok(Subject::Support(SupportKey {
                kind,
                subject: support_subject(kind, k.field("subject")?)?,
            }))
        }
        "content" => Err(CollectionsArtifactError::new(
            Kind::UnsupportedFeature,
            "content subjects need the content feature",
        )),
        _ => Err(shape("unknown subject kind")),
    }
}

fn description(value: &CanonicalValue) -> Result<Description> {
    let r = Record::open(value, "description", &["focus", "permits", "limits"])?;
    let focus = r.field("focus")?;
    match variant_kind(focus, "focus")?.as_str() {
        "slot" => {}
        "entries" => {
            return Err(CollectionsArtifactError::new(
                Kind::UnsupportedFeature,
                "entries focus needs the traversal feature",
            ))
        }
        _ => return Err(shape("unknown focus kind")),
    }
    let f = Record::open(focus, "focus", &["kind", "place"])?;
    let mut permits = Vec::new();
    for permit in array(r.field("permits")?, "permits")? {
        permits.push(match nonempty_text(permit, "permit")? {
            "add" => Permit::Add,
            "get" => Permit::Get,
            "remove" => Permit::Remove,
            "replace" => Permit::Replace,
            "iter" => {
                return Err(CollectionsArtifactError::new(
                    Kind::UnsupportedFeature,
                    "iter needs the traversal feature",
                ))
            }
            _ => return Err(shape("unknown permit")),
        });
    }
    Ok(Description {
        place: place(f.field("place")?)?,
        permits,
        limits: limits(r.field("limits")?)?,
    })
}

fn reading(value: &CanonicalValue) -> Result<Reading> {
    let r = Record::open(
        value,
        "reading",
        &[
            "operation",
            "basis",
            "description",
            "status",
            "support",
            "workUsed",
        ],
    )?;
    let status_value = r.field("status")?;
    let status = match variant_kind(status_value, "status")?.as_str() {
        "present" => {
            let s = Record::open(status_value, "status", &["kind", "value"])?;
            ReadingStatus::Present(typed(s.field("value")?)?)
        }
        "absent" => {
            Record::open(status_value, "status", &["kind"])?;
            ReadingStatus::Absent
        }
        "unavailable" => {
            let s = Record::open(status_value, "status", &["kind", "subject"])?;
            ReadingStatus::Unavailable(subject(s.field("subject")?)?)
        }
        "incomplete" => {
            let s = Record::open(status_value, "status", &["kind", "subject"])?;
            ReadingStatus::Incomplete(subject(s.field("subject")?)?)
        }
        "entries" => {
            return Err(CollectionsArtifactError::new(
                Kind::UnsupportedFeature,
                "entries status needs the traversal feature",
            ))
        }
        _ => return Err(shape("unknown reading status")),
    };
    Ok(Reading {
        operation: operation(r.field("operation")?)?,
        basis: basis(r.field("basis")?)?,
        description: description(r.field("description")?)?,
        status,
        support: support(r.field("support")?)?,
        work_used: uint(r.field("workUsed")?, "workUsed")?,
    })
}

/// Nesting is bounded by the canonical decoder's depth limit.
fn request(value: &CanonicalValue) -> Result<Request> {
    let kind = variant_kind(value, "request")?;
    let leaf = |fields: &[&str]| Record::open(value, "request", fields);
    match kind.as_str() {
        "group" => {
            let r = leaf(&["kind", "requests"])?;
            let children = array(r.field("requests")?, "requests")?
                .iter()
                .map(request)
                .collect::<Result<_>>()?;
            Ok(Request::Group(children))
        }
        "get" => Ok(Request::Get(place(
            leaf(&["kind", "place"])?.field("place")?,
        )?)),
        "remove" => Ok(Request::Remove(place(
            leaf(&["kind", "place"])?.field("place")?,
        )?)),
        "add" | "replace" => {
            let r = leaf(&["kind", "place", "value"])?;
            let p = place(r.field("place")?)?;
            let v = typed(r.field("value")?)?;
            Ok(if kind == "add" {
                Request::Add(p, v)
            } else {
                Request::Replace(p, v)
            })
        }
        "iter" => Err(CollectionsArtifactError::new(
            Kind::UnsupportedFeature,
            "iter needs the traversal feature",
        )),
        "ensure" => Err(CollectionsArtifactError::new(
            Kind::UnsupportedFeature,
            "ensure needs the content feature",
        )),
        _ => Err(shape("unknown request kind")),
    }
}

fn candidate(value: &CanonicalValue) -> Result<Candidate> {
    let r = Record::open(
        value,
        "candidate",
        &[
            "operation",
            "basis",
            "limits",
            "requests",
            "support",
            "mutations",
            "ensures",
            "workUsed",
        ],
    )?;
    if !array(r.field("ensures")?, "ensures")?.is_empty() {
        return Err(CollectionsArtifactError::new(
            Kind::UnsupportedFeature,
            "ensures need the content feature",
        ));
    }
    let requests = array(r.field("requests")?, "requests")?
        .iter()
        .map(request)
        .collect::<Result<_>>()?;
    let mutations = array(r.field("mutations")?, "mutations")?
        .iter()
        .map(request)
        .collect::<Result<_>>()?;
    Ok(Candidate {
        operation: operation(r.field("operation")?)?,
        basis: basis(r.field("basis")?)?,
        limits: limits(r.field("limits")?)?,
        requests,
        support: support(r.field("support")?)?,
        mutations,
        work_used: uint(r.field("workUsed")?, "workUsed")?,
    })
}

fn outcome(value: &CanonicalValue) -> Result<Outcome> {
    let r = Record::open(
        value,
        "outcome",
        &["operation", "basis", "status", "workUsed"],
    )?;
    let status_value = r.field("status")?;
    let status = match variant_kind(status_value, "status")?.as_str() {
        "admitted" => {
            let s = Record::open(status_value, "status", &["kind", "receipt"])?;
            OutcomeStatus::Admitted(typed(s.field("receipt")?)?)
        }
        "refused" => {
            let s = Record::open(status_value, "status", &["kind", "failure"])?;
            let f = Record::open(
                s.field("failure")?,
                "failure",
                &["category", "code", "subject"],
            )?;
            let code_name = f.text("code")?;
            let (code, _, category) = FAILURE_CODES
                .iter()
                .find(|(_, name, _)| *name == code_name)
                .ok_or_else(|| {
                    CollectionsArtifactError::new(Kind::UnknownFailureCode, "unknown failure code")
                })?;
            let category_name = f.text("category")?;
            let declared = FAILURE_CATEGORIES
                .iter()
                .find(|(_, name)| *name == category_name)
                .map(|(c, _)| *c);
            if declared != Some(*category) {
                return Err(CollectionsArtifactError::new(
                    Kind::FailureCategoryMismatch,
                    "failure category does not match its code",
                ));
            }
            OutcomeStatus::Refused {
                code: *code,
                subject: subject(f.field("subject")?)?,
            }
        }
        _ => return Err(shape("unknown outcome status")),
    };
    Ok(Outcome {
        operation: operation(r.field("operation")?)?,
        basis: basis(r.field("basis")?)?,
        status,
        work_used: uint(r.field("workUsed")?, "workUsed")?,
    })
}

fn features(value: &CanonicalValue) -> Result<Vec<CollectionsFeature>> {
    let items = array(value, "features")?;
    if items.len() > 3 {
        return Err(CollectionsArtifactError::new(
            Kind::TooManyFeatures,
            "more than three features",
        ));
    }
    let all = [
        CollectionsFeature::Content,
        CollectionsFeature::Slot,
        CollectionsFeature::Traversal,
    ];
    let mut parsed = Vec::with_capacity(items.len());
    for item in items {
        let CanonicalValue::Text(name) = item else {
            return Err(CollectionsArtifactError::new(
                Kind::UnknownFeature,
                "feature is not text",
            ));
        };
        let feature = all
            .into_iter()
            .find(|f| feature_name(*f) == name)
            .ok_or_else(|| {
                CollectionsArtifactError::new(Kind::UnknownFeature, "unknown feature")
            })?;
        parsed.push(feature);
    }
    Ok(parsed)
}

/// Parse the envelope in contract order, then the body.
pub(super) fn artifact(value: &CanonicalValue) -> Result<CollectionsArtifact> {
    // The version and semantic coordinate are checked before any closed shape,
    // so a newer artifact with different fields still reports its version.
    let version = lookup(value, "apiVersion");
    if !matches!(version, Some(CanonicalValue::Text(v)) if v == COLLECTIONS_ARTIFACT_API_VERSION) {
        return Err(CollectionsArtifactError::new(
            Kind::UnsupportedVersion,
            "unsupported artifact version",
        ));
    }
    let semantics_id = lookup(value, "semantics").and_then(|s| lookup(s, "id"));
    if !matches!(semantics_id, Some(CanonicalValue::Text(v)) if v == COLLECTIONS_SEMANTICS_ID) {
        return Err(CollectionsArtifactError::new(
            Kind::UnknownSemantics,
            "unknown semantic contract",
        ));
    }
    let r = Record::open(
        value,
        "artifact",
        &["apiVersion", "semantics", "features", "kind", "body"],
    )?;
    let semantics = Record::open(r.field("semantics")?, "semantics", &["id", "digest"])?;
    let semantics_digest = digest(semantics.field("digest")?)?;
    let features = features(r.field("features")?)?;
    let body_value = r.field("body")?;
    let kind = match r.field("kind")? {
        CanonicalValue::Text(k) => k.as_str(),
        _ => return Err(shape("kind is not text")),
    };
    // Feature-set ordering and support are checked before the body is parsed.
    super::validate::features(&features)?;
    let body = match kind {
        "description" => ArtifactBody::Description(description(body_value)?),
        "reading" => ArtifactBody::Reading(reading(body_value)?),
        "candidate" => ArtifactBody::Candidate(candidate(body_value)?),
        "outcome" => ArtifactBody::Outcome(outcome(body_value)?),
        _ => {
            return Err(CollectionsArtifactError::new(
                Kind::UnknownKind,
                "unknown artifact kind",
            ))
        }
    };
    Ok(CollectionsArtifact {
        semantics_digest,
        features,
        body,
    })
}

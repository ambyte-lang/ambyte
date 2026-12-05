//! This module owns the logical order of places, collections and support facts.
//!
//! Order compares the complete namespace resource first, then the root, the
//! owner path (prefix first), the field, and the key, each by its canonical
//! encoded bytes, as `collections-wire-v1.md` fixes.

use super::encode::{resource, root, typed};
use super::error::CollectionsArtifactError;
use super::model::{Collection, Place, SupportKind, SupportSubject};
use crate::canonical::{encode_canonical_cbor, CanonicalValue};

/// Sort key of a collection.
pub(super) type CollectionKey = (Vec<u8>, Vec<u8>, Vec<(Vec<u8>, Vec<u8>)>, Vec<u8>);

/// Sort key of a place.
pub(super) type PlaceKey = (CollectionKey, Vec<u8>);

pub(super) fn collection_key(
    value: &Collection,
) -> Result<CollectionKey, CollectionsArtifactError> {
    let mut owner = Vec::with_capacity(value.owner.len());
    for component in &value.owner {
        owner.push((
            encode_canonical_cbor(&CanonicalValue::Text(component.field.clone()))?,
            encode_canonical_cbor(&typed(&component.key))?,
        ));
    }
    Ok((
        encode_canonical_cbor(&resource(&value.namespace))?,
        encode_canonical_cbor(&root(&value.root))?,
        owner,
        encode_canonical_cbor(&CanonicalValue::Text(value.field.clone()))?,
    ))
}

pub(super) fn place_key(value: &Place) -> Result<PlaceKey, CollectionsArtifactError> {
    Ok((
        collection_key(&value.collection)?,
        encode_canonical_cbor(&typed(&value.key))?,
    ))
}

/// Sort key of a support key: kind order, then the subject's logical order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum SubjectKey {
    Place(PlaceKey),
    Collection(CollectionKey),
}

pub(super) fn support_key(
    kind: SupportKind,
    subject: &SupportSubject,
) -> Result<(SupportKind, SubjectKey), CollectionsArtifactError> {
    Ok((
        kind,
        match subject {
            SupportSubject::Place(p) => SubjectKey::Place(place_key(p)?),
            SupportSubject::Collection(c) => SubjectKey::Collection(collection_key(c)?),
        },
    ))
}

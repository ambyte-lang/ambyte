//! This module owns strict access to decoded package values: a map must have exactly the expected fields and
//! each field exactly the expected kind, so an artifact that carries anything more is refused, not skimmed.

use super::cbor::{decode, Cbor};
use super::{Refusal, TranslateError};

pub(super) type Entries = [(String, Cbor)];

pub(super) fn malformed(what: &str) -> TranslateError {
    TranslateError::Malformed(what.to_owned())
}

pub(super) fn unsupported(what: impl Into<String>) -> TranslateError {
    TranslateError::Unsupported(what.into())
}

/// The entries of a map that has exactly these fields, in any order.
pub(super) fn record<'a>(
    value: &'a Cbor,
    what: &str,
    fields: &[&str],
) -> Result<&'a Entries, TranslateError> {
    let Cbor::Map(entries) = value else {
        return Err(malformed(&format!("{what} is not a map")));
    };
    let exact = entries.len() == fields.len()
        && fields
            .iter()
            .all(|f| entries.iter().any(|(key, _)| key == f));
    if exact {
        Ok(entries)
    } else {
        let has = |key: &str| entries.iter().any(|(k, _)| k == key);
        Err(TranslateError::Refused(Refusal::FieldSet {
            map: what.to_owned(),
            missing: fields
                .iter()
                .filter(|f| !has(f))
                .map(|f| (*f).to_owned())
                .collect(),
            extra: entries
                .iter()
                .filter(|(key, _)| !fields.contains(&key.as_str()))
                .map(|(key, _)| key.clone())
                .collect(),
            found: entries.len(),
            expected: fields.len(),
        }))
    }
}

/// The entries of a map, whatever its fields.
pub(super) fn entries<'a>(value: &'a Cbor, what: &str) -> Result<&'a Entries, TranslateError> {
    match value {
        Cbor::Map(entries) => Ok(entries),
        _ => Err(malformed(&format!("{what} is not a map"))),
    }
}

pub(super) fn get<'a>(entries: &'a Entries, key: &str) -> Result<&'a Cbor, TranslateError> {
    entries
        .iter()
        .find_map(|(k, value)| (k == key).then_some(value))
        .ok_or_else(|| malformed(&format!("field {key} is missing")))
}

pub(super) fn text<'a>(entries: &'a Entries, key: &str) -> Result<&'a str, TranslateError> {
    match get(entries, key)? {
        Cbor::Text(text) => Ok(text),
        _ => Err(malformed(&format!("field {key} is not text"))),
    }
}

pub(super) fn uint(entries: &Entries, key: &str) -> Result<u64, TranslateError> {
    match get(entries, key)? {
        Cbor::Uint(value) => Ok(*value),
        _ => Err(malformed(&format!(
            "field {key} is not an unsigned integer"
        ))),
    }
}

pub(super) fn array<'a>(entries: &'a Entries, key: &str) -> Result<&'a [Cbor], TranslateError> {
    match get(entries, key)? {
        Cbor::Array(items) => Ok(items),
        _ => Err(malformed(&format!("field {key} is not an array"))),
    }
}

/// The CBOR item embedded in a byte-string field.
pub(super) fn embedded(entries: &Entries, key: &str) -> Result<Cbor, TranslateError> {
    match get(entries, key)? {
        Cbor::Bytes(bytes) => decode(bytes).map_err(TranslateError::Cbor),
        _ => Err(malformed(&format!(
            "field {key} is not an embedded artifact"
        ))),
    }
}

/// Require a text field to have one value; anything else is a construct or version outside the translator.
pub(super) fn expect(entries: &Entries, key: &str, value: &str) -> Result<(), TranslateError> {
    let found = text(entries, key)?;
    if found == value {
        Ok(())
    } else {
        Err(unsupported(format!("{key} is {found}, expected {value}")))
    }
}

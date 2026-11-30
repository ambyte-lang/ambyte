//! The current schema's `semanticBound` (Echo's ruling C008, Table 55): a map
//! of exactly `tariff`, nonempty text, and `units`, an unsigned integer.
//!
//! The valid value is the compiler's own typed-read Target IR golden, which
//! `cargo xtask target-ir-goldens` checks against the compiler's output.
use super::*;

const BOUNDED_READ_TARGET_IR: &[u8] =
    include_bytes!("../../../../fixtures/target-ir/canonical/echo-bounded-read.target-ir.cbor");

fn produced() -> CanonicalValue {
    decode_canonical_cbor(BOUNDED_READ_TARGET_IR).expect("canonical Target IR golden")
}

fn bound_mut(value: &mut CanonicalValue) -> &mut CanonicalValue {
    let intents = map_value_mut(value, "intents");
    map_value_mut(map_value_mut(intents, "replaceRange"), "semanticBound")
}

fn validate(value: &CanonicalValue) -> Result<(), ProviderArtifactSchemaValidationErrorKind> {
    assemble(canonical_target_profile_contract_resources())
        .validate_domain(TARGET_IR_ARTIFACT_DIGEST_DOMAIN, value)
}

#[test]
fn current_schema_accepts_the_typed_read_semantic_bound() {
    validate(&produced()).expect("the compiler's typed-read Target IR is schema-valid");
}

#[test]
fn current_schema_refuses_a_semantic_bound_without_units() {
    let mut value = produced();
    remove_map_field(bound_mut(&mut value), "units");
    assert_eq!(
        validate(&value),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

#[test]
fn current_schema_refuses_a_semantic_bound_with_an_extra_key() {
    let mut value = produced();
    let CanonicalValue::Map(entries) = bound_mut(&mut value) else {
        panic!("semanticBound is a map")
    };
    entries.push((text("version"), CanonicalValue::Integer(2)));
    assert_eq!(
        validate(&value),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

#[test]
fn current_schema_refuses_non_integer_units() {
    let mut value = produced();
    *map_value_mut(bound_mut(&mut value), "units") = text("1048584");
    assert_eq!(
        validate(&value),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

#[test]
fn current_schema_refuses_negative_units() {
    let mut value = produced();
    *map_value_mut(bound_mut(&mut value), "units") = CanonicalValue::Integer(-1);
    assert_eq!(
        validate(&value),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

#[test]
fn current_schema_refuses_an_empty_tariff() {
    let mut value = produced();
    *map_value_mut(bound_mut(&mut value), "tariff") = text("");
    assert_eq!(
        validate(&value),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

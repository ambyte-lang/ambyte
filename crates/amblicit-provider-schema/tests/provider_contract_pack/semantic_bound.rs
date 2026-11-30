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

/// A compiled Core with a named `Bytes` record `Fact` (`{kind: "Bytes", max: 7}`)
/// added to its type table.
fn core_with_a_bytes_record() -> CanonicalValue {
    let source = r"package bytes.example@1;
type Input = { fact: Bytes<max=7> };
intent evaluate(input: Input) returns Bytes<max=7> profile p.read basis none budget <= p.small {
  return input.fact;
}
";
    let context = CompilerContext::new()
        .with_operation_profile("p.read", "continuum.profile.read-only/v1")
        .with_budget(
            "p.small",
            CoreBudget {
                max_steps: 1024,
                max_allocated_bytes: 4096,
                max_output_bytes: 1024,
            },
        );
    let core = compile_to_core(&parse_module(source).expect("source"), &context)
        .expect("compiles to Core");
    let mut value = decode_canonical_cbor(&encode_core_module(&core).expect("Core encodes"))
        .expect("canonical");
    let CanonicalValue::Map(types) = map_value_mut(&mut value, "types") else {
        panic!("types is a map")
    };
    types.insert(
        0,
        (
            text("Fact"),
            map(vec![
                ("kind", text("Bytes")),
                ("max", CanonicalValue::Integer(7)),
            ]),
        ),
    );
    value
}

/// Echo's lookup matrix has a `Bytes` record with an extra field, which a
/// bound must not price. The compiler's typed Core cannot represent one
/// (`CoreType::Bytes` has exactly `min` and `max`), so the compiler can
/// neither produce nor price it; the boundary that sees such bytes is the
/// Core schema, which refuses them.
#[test]
fn current_schema_refuses_a_bytes_record_with_an_extra_field() {
    let pack = assemble(canonical_target_profile_contract_resources());
    let mut core = core_with_a_bytes_record();
    pack.validate_domain(CORE_MODULE_DIGEST_DOMAIN, &core)
        .expect("the control Core is schema-valid");
    let fact = map_value_mut(map_value_mut(&mut core, "types"), "Fact");
    let CanonicalValue::Map(entries) = fact else {
        panic!("a Bytes record is a map")
    };
    entries.push((text("extra"), CanonicalValue::Null));
    assert_eq!(
        pack.validate_domain(CORE_MODULE_DIGEST_DOMAIN, &core),
        Err(ProviderArtifactSchemaValidationErrorKind::SchemaMismatch)
    );
}

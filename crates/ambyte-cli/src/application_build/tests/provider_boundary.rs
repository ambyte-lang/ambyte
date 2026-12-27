//! Test the application build's WIT byte boundary, independent of any guest's semantics.

use super::super::{
    admitted_verification_request, bind_target_provider_manifest, bound_artifact, host_limits,
    lowering_contract, lowering_inputs, response_limits, validate_provider_lowering_request,
    verification_contract, verification_inputs, ProviderArtifact, ProviderArtifactSchemaRegistry,
    ProviderLoweringOutputKind, ProviderLoweringOutputRequest, ProviderLoweringRequest,
    ProviderVerificationOutputKind, ProviderVerificationOutputRequest, ProviderVerificationRequest,
    ResolvedProviderSchemaArtifact, SourceArtifact, CORE_MODULE_DIGEST_DOMAIN, PACKAGE_DOMAIN,
    PACKAGE_ROLE, SOURCE_DOMAIN, TARGET_IR_ARTIFACT_DIGEST_DOMAIN, TARGET_PROFILE_API_VERSION,
    TARGET_PROVIDER_PROTOCOL_VERSION, VERIFICATION_REPORT_DOMAIN, VERIFICATION_REPORT_ROLE,
};
use super::{
    decode_lawpack_adapter, external_action_loaded_lawpack, lawpack_ref,
    provider_manifest_with_schema_count, result_projection_artifact, test_ok, BTreeSet,
    CanonicalValue, LoadedLawpack, ProviderSchemaBinding, ProviderSchemaFormat, OPAQUE_SCHEMA,
    OPAQUE_SCHEMA_DIGEST,
};
use ambyte_provider_host_wasmtime::{
    provider_lowering_input_bytes, provider_verification_input_bytes,
};
use ambyte_syntax::{
    encode_canonical_cbor, validate_provider_lowering_result,
    ProviderInvocationValidationFailureKind, ProviderLoweringOutputArtifact,
    ProviderLoweringResult, ProviderLoweringSuccess, ValidatedLawpackAdapter,
};
use std::sync::Arc;

// Byte oracle from the provider architecture. A successful package costs an
// additional 33 bytes of role and 25 of domain inside the response cap.
const PACKAGE_BYTES: usize = 2_097_152 - 33 - 25;
const LOWERING_BYTES: u64 = 1_048_576;
const VERIFICATION_BYTES: u64 = 3_145_811;

fn registry(request: &ProviderLoweringRequest) -> ProviderArtifactSchemaRegistry {
    // The test schema permits arbitrary canonical values, so only the host's
    // envelope and budget rules constrain the synthetic provider's output.
    let mut manifest = provider_manifest_with_schema_count(1);
    let schema = &mut manifest.artifacts[0];
    schema.resource.digest = Some(OPAQUE_SCHEMA_DIGEST.to_owned());
    let role = schema.role.clone();
    let domains = request
        .semantic_inputs
        .iter()
        .map(|input| input.artifact.artifact.domain.as_str())
        .chain([
            CORE_MODULE_DIGEST_DOMAIN,
            TARGET_PROFILE_API_VERSION,
            PACKAGE_DOMAIN,
            VERIFICATION_REPORT_DOMAIN,
        ])
        .collect::<BTreeSet<_>>();
    manifest.schema_bindings = domains
        .iter()
        .map(|domain| ProviderSchemaBinding {
            domain: (*domain).to_owned(),
            schema_role: role.clone(),
            format: ProviderSchemaFormat::SelfContainedCddlV1,
            root_rule: "opaque-artifact".to_owned(),
        })
        .collect();
    let proof = test_ok(bind_target_provider_manifest(&manifest), "bind test schema");
    test_ok(
        ProviderArtifactSchemaRegistry::from_manifest(
            &proof,
            [ResolvedProviderSchemaArtifact {
                role,
                bytes: Arc::from(OPAQUE_SCHEMA),
            }],
            domains,
        ),
        "load test registry",
    )
}

fn encode(value: &CanonicalValue) -> Vec<u8> {
    test_ok(encode_canonical_cbor(value), "encode boundary artifact")
}

struct Inputs {
    loaded: LoadedLawpack,
    adapter: ValidatedLawpackAdapter,
    source: SourceArtifact,
}

impl Inputs {
    fn new() -> Self {
        let loaded = external_action_loaded_lawpack();
        let adapter = test_ok(
            decode_lawpack_adapter(&loaded.bundle, "echo.dpo@1", &loaded.adapter_bytes),
            "decode adapter",
        );
        let source = SourceArtifact {
            domain: SOURCE_DOMAIN,
            kind: "edict-source",
            bytes: encode(&CanonicalValue::Null),
        };
        Self {
            loaded,
            adapter,
            source,
        }
    }

    fn lowering(&self) -> ProviderLoweringRequest {
        let inputs = test_ok(
            lowering_inputs(
                &self.loaded,
                &self.adapter,
                &lawpack_ref("test.configuration@1", 1),
                "test@1",
                &self.source,
                &self.source.bytes,
                &result_projection_artifact(),
            ),
            "lowering closure",
        );
        ProviderLoweringRequest {
            protocol_version: TARGET_PROVIDER_PROTOCOL_VERSION,
            core: test_ok(
                bound_artifact("test@1", CORE_MODULE_DIGEST_DOMAIN, &self.source.bytes),
                "bind Core",
            ),
            target_profile: test_ok(
                bound_artifact("echo.dpo@1", TARGET_PROFILE_API_VERSION, &self.source.bytes),
                "bind profile",
            ),
            semantic_inputs: inputs,
            requested_outputs: vec![ProviderLoweringOutputRequest {
                role: PACKAGE_ROLE.to_owned(),
                kind: ProviderLoweringOutputKind::GeneratedArtifact,
                domain: PACKAGE_DOMAIN.to_owned(),
            }],
            limits: response_limits(),
        }
    }

    fn full_request(&self) -> (ProviderLoweringRequest, ProviderArtifactSchemaRegistry) {
        let mut request = self.lowering();
        let registry = registry(&request);
        let contract = lowering_contract(
            &request.core,
            &request.target_profile,
            &request.semantic_inputs,
        );
        let baseline = test_ok(
            validate_provider_lowering_request(&registry, &contract, &request),
            "validate small request",
        );
        let size = test_ok(
            provider_lowering_input_bytes(&baseline),
            "measure small request",
        );
        // Replace a one-byte null with a byte string whose CBOR header takes five bytes.
        let padding = test_ok(
            usize::try_from(LOWERING_BYTES - size + 1 - 5),
            "Core padding",
        );
        let bytes = encode(&CanonicalValue::Bytes(vec![0; padding]));
        request.core = test_ok(
            bound_artifact("test@1", CORE_MODULE_DIGEST_DOMAIN, &bytes),
            "bind full Core",
        );
        (request, registry)
    }

    fn verification(
        &self,
        request: &ProviderLoweringRequest,
        package: &[u8],
    ) -> ProviderVerificationRequest {
        let inputs = test_ok(
            verification_inputs(
                &self.loaded,
                &self.adapter,
                &lawpack_ref("test.configuration@1", 1),
                "test@1",
                &self.source,
                package,
                &result_projection_artifact(),
            ),
            "verification closure",
        );
        ProviderVerificationRequest {
            protocol_version: TARGET_PROVIDER_PROTOCOL_VERSION,
            core: request.core.clone(),
            target_profile: request.target_profile.clone(),
            target_ir: test_ok(
                bound_artifact(
                    &self.adapter.target_ir().id,
                    TARGET_IR_ARTIFACT_DIGEST_DOMAIN,
                    &self.source.bytes,
                ),
                "bind target IR",
            ),
            semantic_inputs: inputs,
            requested_outputs: vec![ProviderVerificationOutputRequest {
                role: VERIFICATION_REPORT_ROLE.to_owned(),
                kind: ProviderVerificationOutputKind::VerifierReport,
                domain: VERIFICATION_REPORT_DOMAIN.to_owned(),
            }],
            limits: response_limits(),
        }
    }
}

fn response(core: &[u8], size: usize) -> ProviderLoweringSuccess {
    let package = |n| {
        encode(&CanonicalValue::Map(vec![
            (
                CanonicalValue::Text("core".to_owned()),
                CanonicalValue::Bytes(core.to_vec()),
            ),
            (
                CanonicalValue::Text("format".to_owned()),
                CanonicalValue::Integer(1),
            ),
            (
                CanonicalValue::Text("certificate".to_owned()),
                CanonicalValue::Bytes(vec![0; n]),
            ),
        ]))
    };
    // The certificate length prefix stays five bytes throughout this range.
    let seed = 1 << 16;
    let bytes = package(size - package(seed).len() + seed);
    assert_eq!(bytes.len(), size);
    ProviderLoweringSuccess {
        outputs: vec![ProviderLoweringOutputArtifact {
            role: PACKAGE_ROLE.to_owned(),
            kind: ProviderLoweringOutputKind::GeneratedArtifact,
            artifact: ProviderArtifact {
                domain: PACKAGE_DOMAIN.to_owned(),
                bytes,
            },
            logical_path: None,
        }],
        diagnostics: vec![],
    }
}

#[test]
fn maximum_response_fits_verification() {
    let inputs = Inputs::new();
    let (request, registry) = inputs.full_request();
    let contract = lowering_contract(
        &request.core,
        &request.target_profile,
        &request.semantic_inputs,
    );
    let validated = test_ok(
        validate_provider_lowering_request(&registry, &contract, &request),
        "validate full request",
    );
    assert_eq!(
        test_ok(
            provider_lowering_input_bytes(&validated),
            "measure lowering"
        ),
        LOWERING_BYTES
    );
    assert_eq!(host_limits().max_input_bytes, LOWERING_BYTES);
    let result: ProviderLoweringResult = Ok(response(&request.core.artifact.bytes, PACKAGE_BYTES));
    let outcome = test_ok(
        validate_provider_lowering_result(&validated, &result),
        "admit maximum response",
    );
    let Some(success) = outcome.response() else {
        panic!("expected a package")
    };
    let [output] = success.outputs.as_slice() else {
        panic!("expected one output")
    };
    let verify = inputs.verification(&request, &output.artifact.bytes);
    let contract = verification_contract(
        &verify.core,
        &verify.target_profile,
        &verify.target_ir,
        &verify.semantic_inputs,
    );
    let admitted = test_ok(
        admitted_verification_request(&registry, &contract, &verify),
        "admit verifier input",
    );
    assert_eq!(
        test_ok(
            provider_verification_input_bytes(&admitted),
            "measure verification"
        ),
        VERIFICATION_BYTES
    );
}

#[test]
fn one_extra_certificate_byte_exceeds_response_limit() {
    let (request, registry) = Inputs::new().full_request();
    let contract = lowering_contract(
        &request.core,
        &request.target_profile,
        &request.semantic_inputs,
    );
    let validated = test_ok(
        validate_provider_lowering_request(&registry, &contract, &request),
        "validate full request",
    );
    let result = Ok(response(&request.core.artifact.bytes, PACKAGE_BYTES + 1));
    let Err(report) = validate_provider_lowering_result(&validated, &result) else {
        panic!("accepted an extra certificate byte")
    };
    assert_eq!(report.failures.len(), 1);
    assert_eq!(
        report.failures[0].kind,
        ProviderInvocationValidationFailureKind::ResponseByteLimitExceeded
    );
}

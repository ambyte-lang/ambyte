//! Response limits (issues #329 and #419).
//!
//! `fixture.large-package` returns a canonical artifact above the former
//! 65,536-byte response cap. `fixture.output-flood` returns a 2 MiB artifact,
//! which with its role is above the 2 MiB package bound.

use amblicit_provider_host_wasmtime::{
    ProviderHostFailureKind, ProviderHostLimits, APPLICATION_BUILD_RESPONSE_LIMITS,
};
use amblicit_syntax::ProviderResponseLimits;

use super::lower_harness_with_response_limits;

/// Oracle: the response cap the application build used before issue #329.
const PREVIOUS_RESPONSE_CAP: u64 = 64 * 1024;

const APPLICATION_BUILD: ProviderHostLimits = ProviderHostLimits::APPLICATION_BUILD;

#[test]
fn application_build_response_cap_is_the_package_bound() {
    // Oracle: issue #419. A package embeds the lowering inputs (at most the
    // 1 MiB lowering input cap) and may add as much again, so the cap is
    // twice the lowering input cap, inside the 3 MiB output ceiling.
    assert_eq!(
        APPLICATION_BUILD_RESPONSE_LIMITS,
        ProviderResponseLimits {
            max_output_count: 1,
            max_diagnostic_count: 8,
            max_total_response_bytes: 2 * 1024 * 1024,
        }
    );
    assert_eq!(
        APPLICATION_BUILD_RESPONSE_LIMITS.max_total_response_bytes,
        2 * APPLICATION_BUILD.max_input_bytes
    );
    const {
        assert!(
            APPLICATION_BUILD_RESPONSE_LIMITS.max_total_response_bytes
                <= APPLICATION_BUILD.max_output_bytes
        );
    }
}

#[test]
fn package_above_the_previous_cap_is_admitted() {
    let mut previous = APPLICATION_BUILD_RESPONSE_LIMITS;
    previous.max_total_response_bytes = PREVIOUS_RESPONSE_CAP;
    let refused = lower_harness_with_response_limits("fixture.large-package", previous);
    let failure = refused
        .host
        .invoke_lowerer(
            &refused.prepared,
            &refused.request,
            refused.schema,
            APPLICATION_BUILD,
        )
        .expect_err("the calibrated package is larger than the previous cap");
    assert_eq!(
        failure.kind(),
        ProviderHostFailureKind::ResponseLimitExceeded
    );

    let admitted = lower_harness_with_response_limits(
        "fixture.large-package",
        APPLICATION_BUILD_RESPONSE_LIMITS,
    );
    let outcome = admitted
        .host
        .invoke_lowerer(
            &admitted.prepared,
            &admitted.request,
            admitted.schema,
            APPLICATION_BUILD,
        )
        .expect("the same package fits the input-derived cap");
    let manifest = outcome.manifest().expect("success manifest");
    assert_eq!(manifest.outputs().len(), 1);
}

#[test]
fn response_above_the_new_cap_is_refused_deterministically() {
    let flood = lower_harness_with_response_limits(
        "fixture.output-flood",
        APPLICATION_BUILD_RESPONSE_LIMITS,
    );
    for _ in 0..2 {
        let failure = flood
            .host
            .invoke_lowerer(
                &flood.prepared,
                &flood.request,
                flood.schema,
                APPLICATION_BUILD,
            )
            .expect_err("a 2 MiB artifact and its role exceed the 2 MiB cap");
        assert_eq!(
            failure.kind(),
            ProviderHostFailureKind::ResponseLimitExceeded
        );
        assert!(failure.validation_report().is_some());
    }
}

/// Oracle: issue #419. The verifier's input is the lowering request (at most
/// the 1 MiB lowering input cap) plus the package (at most the response cap)
/// plus the request envelope; the envelope measured 100 bytes, and 4,096 are
/// allowed.
#[test]
fn verifier_input_cap_holds_a_full_request_and_a_full_package() {
    let lowering_input_cap = ProviderHostLimits::APPLICATION_BUILD.max_input_bytes;
    let verifier = ProviderHostLimits::APPLICATION_BUILD_VERIFICATION;
    assert_eq!(lowering_input_cap, 1024 * 1024);
    assert_eq!(
        verifier.max_input_bytes,
        lowering_input_cap + APPLICATION_BUILD_RESPONSE_LIMITS.max_total_response_bytes + 4096
    );
    let mut lowerer_except_input = verifier;
    lowerer_except_input.max_input_bytes = lowering_input_cap;
    assert_eq!(lowerer_except_input, ProviderHostLimits::APPLICATION_BUILD);
}

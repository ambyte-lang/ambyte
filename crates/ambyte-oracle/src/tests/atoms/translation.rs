//! The narrow translator, run on the real retained package.
//!
//! The fixture `fixtures/node-atom-read/single-executable-operation-package.hex` is Echo's retained file,
//! copied unchanged from `crates/warp-core/tests/fixtures/edict-node-read/` at Echo `d35b68a2` (the file is
//! the same at Echo `089c849f`). Echo's fixture README records that the package was produced by the public
//! compiler at [`COMPILER_COMMIT`] with Echo's ordered publication at [`ECHO_PUBLICATION_COMMIT`].
//!
//! Oracle: the expected plan and metadata were read by hand from an independent dump of the package (a
//! separate CBOR reader), not from the translator's output. The package pin is Echo's own recorded pin.
//! Charges use the published `ambyte-tariff/2` (a = 5, b = 1, cmp 2, require 1); Table 3 of
//! `docs/design/ambyte-tariff-2-decision.md` gives the same sums.

use super::{
    address, admit, admit_fixture, atoms, bytes, check_fields, grant, published,
    typed_atom_versions, Want, DOCUMENT,
};
use crate::context::{AdmissionError, AdmittedContext};
use crate::ir::{CmpOp, Op, Site, Value};
use crate::observation::{FailureCode, Outcome, ReadDep};
use crate::package::{
    package_digest, translate, ArtifactVersions, CborError, DeclaredCeilings, Event, GuardSite,
    Origin, Parameter, ReadSite, TranslateError, Translation,
};
use crate::tariff::Tariff;
use crate::tests::{invocation, n, occ, program, region, step};

const PACKAGE_HEX: &str =
    include_str!("../fixtures/node-atom-read/single-executable-operation-package.hex");
/// SHA-256 of the 10,473 package bytes. (The hex file itself, 20,947 bytes with its newline, has SHA-256
/// `9887939fea829a9188b36759f114eec4dfe089d9bf8c085988a7ef29770f6d1c`.)
const PACKAGE_SHA256: &str = "afd931700018312d6c0d1e249871313d2c21c0ece1ae41d1f17f2be7af9e5284";
/// Echo's pin for this package: its `echo.operation-package/v1` domain-framed digest.
const PACKAGE_PIN: &str = "a2ae35d39ae74a26da916544464529bc6c7af32a76b6e6f354ef79c5063ab109";
/// The compiler commit that produced the package, from Echo's fixture README.
pub(crate) const COMPILER_COMMIT: &str = "2405a550e93e1e97fff640caa44bbd0f65ffff3c";
/// The Echo commit of the ordered publication the package was built with, from the same README.
pub(crate) const ECHO_PUBLICATION_COMMIT: &str = "2b76c5deb4fe2ebb8c354f5de9ff98f6f41dccf7";
/// The read's declared maximum in the package: the `max` of `jedit.text@1.FactBytes`.
const DECLARED_MAX: u64 = 1_048_576;

fn package() -> Vec<u8> {
    let digits = PACKAGE_HEX.trim().as_bytes();
    digits
        .chunks(2)
        .map(|pair| {
            let text = std::str::from_utf8(pair).expect("hex text");
            u8::from_str_radix(text, 16).expect("hex digits")
        })
        .collect()
}

fn hex(digest: [u8; 32]) -> String {
    use std::fmt::Write as _;
    digest.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

fn pin() -> [u8; 32] {
    package_digest(&package())
}

/// The translation of the retained package under its own pin.
fn retained() -> Translation {
    translate(&package(), pin()).expect("the retained package translates")
}

/// The package with every occurrence of one text replaced by another of the same length, so every
/// enclosing length still holds.
fn patched(from: &str, to: &str) -> Vec<u8> {
    assert_eq!(from.len(), to.len(), "a patch must keep the length");
    let mut bytes = package();
    let mut found = 0;
    for at in 0..bytes.len().saturating_sub(from.len()) {
        if &bytes[at..at + from.len()] == from.as_bytes() {
            bytes[at..at + to.len()].copy_from_slice(to.as_bytes());
            found += 1;
        }
    }
    assert!(found > 0, "{from} does not occur in the package");
    bytes
}

#[test]
fn fixture_is_the_pinned_package() {
    use sha2::{Digest, Sha256};
    let bytes = package();
    let sha: [u8; 32] = Sha256::digest(&bytes).into();
    assert_eq!(
        (
            bytes.len(),
            hex(sha).as_str(),
            hex(package_digest(&bytes)).as_str()
        ),
        (10_473, PACKAGE_SHA256, PACKAGE_PIN)
    );
    assert_eq!(
        (COMPILER_COMMIT.len(), ECHO_PUBLICATION_COMMIT.len()),
        (40, 40)
    );
}

#[test]
fn translates_the_read_the_comparison_and_the_guard_in_artifact_order() {
    let translation = retained();
    let read = Op::ReadAtom {
        address: n("arg.0.address"),
        max_bytes: DECLARED_MAX,
    };
    let predicate = "replaceRange.require.0/predicate";
    let expected = program(
        "jedit.text.replace_range@1.replaceRange",
        &["arg.0.address", "arg.0.expected"],
        region(
            vec![
                step(1, "local.0", read),
                step(
                    2,
                    predicate,
                    Op::Cmp(CmpOp::Eq, n("local.0"), n("arg.0.expected")),
                ),
                step(3, "", Op::Require(n(predicate))),
            ],
            Some("local.0"),
        ),
    );
    assert_eq!(translation.plan, expected);
}

#[test]
fn keeps_the_artifact_occurrence_of_every_site() {
    let translation = retained();
    let origin = |site, id: &str, event| Origin {
        site: Site(site),
        artifact_id: id.to_owned(),
        event,
    };
    assert_eq!(
        translation.origins,
        [
            origin(1, "replaceRange.step.0", Event::AtomRead),
            origin(2, "replaceRange.require.0", Event::Comparison),
            origin(3, "replaceRange.require.0", Event::Guard),
        ]
    );
}

#[test]
fn keeps_declared_bounds_failure_coordinates_and_versions() {
    let translation = retained();
    let path = |fields: &[&str]| fields.iter().map(|f| (*f).to_owned()).collect::<Vec<_>>();
    let parameter = |name: &str, fields: &[&str]| Parameter {
        name: name.to_owned(),
        path: path(fields),
    };
    let read = ReadSite {
        site: Site(1),
        max_bytes: DECLARED_MAX,
        missing: n("text.FactMissing"),
        not_atom: n("text.FactMalformed"),
        type_mismatch: n("text.FactMalformed"),
        too_large: n("text.FactMalformed"),
    };
    let guard = GuardSite {
        site: Site(3),
        reason: n("text.BasisNotCanonical"),
    };
    let ceilings = DeclaredCeilings {
        max_steps: 1_048_576,
        max_allocated_bytes: 16_777_216,
        max_output_bytes: 8_388_608,
        max_reads: 64,
        max_read_bytes: 1_048_576,
    };
    let versions = ArtifactVersions {
        package: n("echo.operation-package/v1"),
        kind: n("compiler-produced-bounded-read/v1"),
        core: n("edict.core/v1"),
        target_ir: n("echo.span-ir/v2"),
        read_intrinsic: n("echo.dpo@1.node-atom-read"),
    };
    assert_eq!(hex(translation.package_digest), PACKAGE_PIN);
    assert_eq!(
        translation.parameters,
        [
            parameter("arg.0.address", &["address"]),
            parameter("arg.0.expected", &["expected"]),
        ]
    );
    assert_eq!(
        (translation.reads, translation.guards),
        (vec![read], vec![guard])
    );
    assert_eq!(translation.application_basis, path(&["address", "nodeId"]));
    assert_eq!(
        (translation.ceilings, translation.versions),
        (ceilings, versions)
    );
}

/// The retained plan's invocation against basis 0.
fn retained_args(at: crate::atom::TypedAddress, expected: &[u8]) -> crate::Invocation {
    invocation(
        &[
            ("arg.0.address", Value::Address(at)),
            ("arg.0.expected", bytes(expected)),
        ],
        0,
    )
}

#[test]
fn translated_plan_is_bounded_at_1_048_584_under_the_published_tariff() {
    let plan = retained().plan;
    // bound: read 5 + 1,048,576 * 1 = 1,048,581, cmp 2, require 1: 1,048,584
    assert_eq!(admit(&plan, published()).static_bound(), 1_048_584);
}

/// The retained plan delivering `stored`, equal to the expected value, under the published tariff.
fn retained_delivers(stored: &[u8], charge: u64) -> Result<(), String> {
    let plan = retained().plan;
    let at = address(1, 2, DOCUMENT);
    let want = Want {
        outcome: Outcome::Value(bytes(stored)),
        reads: vec![ReadDep::Atom(at)],
        charge,
    };
    let ctx = admit(&plan, published());
    check_fields(
        &plan,
        &ctx,
        &atoms(&[(at, stored)]),
        &retained_args(at, stored),
        &want,
    )
}

#[test]
fn translated_plan_reads_five_bytes_for_13() {
    // charge: read 5 + 5*1 = 10, cmp 2, require 1: 13
    assert_eq!(retained_delivers(b"alpha", 13), Ok(()));
}

#[test]
fn translated_plan_reads_one_byte_for_9() {
    // charge: read 5 + 1*1 = 6, cmp 2, require 1: 9
    assert_eq!(retained_delivers(b"a", 9), Ok(()));
}

#[test]
fn translated_plan_reads_an_empty_value_for_8() {
    // charge: read 5 + 0*1 = 5, cmp 2, require 1: 8
    assert_eq!(retained_delivers(b"", 8), Ok(()));
}

#[test]
fn translated_plan_fails_at_the_read_site_for_an_absent_atom() {
    let plan = retained().plan;
    let at = address(1, 2, DOCUMENT);
    // charge: read attempt 5; the comparison and the guard are inactive: 5
    let want = Want {
        outcome: Outcome::Failures(vec![occ(&[], 1, &[], FailureCode::Missing)]),
        reads: vec![ReadDep::AtomAbsent(at)],
        charge: 5,
    };
    let inv = invocation(
        &[
            ("arg.0.address", Value::Address(at)),
            ("arg.0.expected", bytes(b"alpha")),
        ],
        0,
    );
    let ctx = admit(&plan, published());
    assert_eq!(check_fields(&plan, &ctx, &atoms(&[]), &inv, &want), Ok(()));
}

#[test]
fn translated_plan_is_not_admissible_under_tariff_1_and_costs_8_under_its_flat_reading() {
    let plan = retained().plan;
    assert_eq!(
        AdmittedContext::admit(&plan, grant(), typed_atom_versions(), Tariff::oracle_v1()),
        // Rule P5: the typed-atom version set pins `ambyte-tariff/2`, so tariff 1 is refused before pricing.
        Err(AdmissionError::TariffNotInProfile(
            "ambyte-oracle-tariff/1".to_owned()
        ))
    );
    let at = address(1, 2, DOCUMENT);
    let flat = admit_fixture(&plan, Tariff::oracle_v1_pricing_atom_reads_as_slot_reads());
    // charge and bound under the flat reading: read 5, cmp 2, require 1: 8, whatever the payload length
    assert_eq!(flat.static_bound(), 8);
    let want = Want {
        outcome: Outcome::Value(bytes(b"alpha")),
        reads: vec![ReadDep::Atom(at)],
        charge: 8,
    };
    let inv = invocation(
        &[
            ("arg.0.address", Value::Address(at)),
            ("arg.0.expected", bytes(b"alpha")),
        ],
        0,
    );
    assert_eq!(
        check_fields(&plan, &flat, &atoms(&[(at, b"alpha")]), &inv, &want),
        Ok(())
    );
}

/// Each patched package is pinned again under its own digest, so the refusal is caused by the construct and
/// not by a stale pin.
#[test]
fn refuses_constructs_outside_the_one_program() {
    let unsupported = |from: &str, to: &str| {
        let bytes = patched(from, to);
        match translate(&bytes, package_digest(&bytes)) {
            Err(TranslateError::Unsupported(what)) => what,
            other => panic!("patch {from} -> {to}: expected Unsupported, got {other:?}"),
        }
    };
    assert_eq!(
        [
            unsupported("echo.dpo@1.node-atom-read", "echo.dpo@1.node-edge-read"),
            unsupported("orderedTargetIrArtifact", "orderedTargetIrArtifacX"),
            unsupported("compiler-produced-bounded-read/v1", "compiler-produced-bounded-read/v2"),
            unsupported("echo.span-ir/v2", "echo.span-ir/v3"),
            unsupported("edict.core/v1", "edict.core/v2"),
            unsupported("compare", "comparX"),
        ],
        [
            "targetIntrinsic is echo.dpo@1.node-edge-read, expected echo.dpo@1.node-atom-read",
            "kind is orderedTargetIrArtifacX, expected orderedTargetIrArtifact",
            "package_kind is compiler-produced-bounded-read/v2, expected compiler-produced-bounded-read/v1",
            "domain is echo.span-ir/v3, expected echo.span-ir/v2",
            "apiVersion is edict.core/v2, expected edict.core/v1",
            "kind is comparX, expected compare",
        ]
    );
}

#[test]
fn refuses_a_package_that_is_not_the_pinned_one() {
    let other = patched("text.FactMissing", "text.FactMissinX");
    assert_eq!(
        translate(&other, pin()),
        Err(TranslateError::NotThePinnedPackage)
    );
}

#[test]
fn refuses_bytes_that_are_not_the_package() {
    let bytes = package();
    let mut trailing = bytes.clone();
    trailing.push(0);
    let repinned = |bytes: &[u8]| translate(bytes, package_digest(bytes));
    assert_eq!(
        (
            repinned(&bytes[..bytes.len() - 1]),
            repinned(&trailing),
            repinned(&[0x01])
        ),
        (
            Err(TranslateError::Cbor(CborError::Truncated)),
            Err(TranslateError::Cbor(CborError::TrailingBytes)),
            Err(TranslateError::Malformed(n("package is not a map"))),
        )
    );
}

/// Sweep over a single-byte change at every seventh offset of the package (1,497 offsets; every offset
/// takes ten seconds in a debug build). Under the retained pin each change is refused: the pin binds every
/// byte. Pinned again under its own digest, a change is refused or translated and never panics; changes in
/// the parts the translator does not read are translated, which is what the pin is for.
#[test]
fn single_byte_changes_are_refused_under_the_retained_pin() {
    let (bytes, pin) = (package(), pin());
    let mut changed = bytes.clone();
    let (mut swept, mut stale, mut refused) = (0_usize, 0_usize, 0_usize);
    for at in (0..bytes.len()).step_by(7) {
        changed[at] ^= 0x01;
        swept += 1;
        stale += usize::from(translate(&changed, pin) == Err(TranslateError::NotThePinnedPackage));
        refused += usize::from(translate(&changed, package_digest(&changed)).is_err());
        changed[at] = bytes[at];
    }
    assert_eq!(
        (swept, stale),
        (1_497, 1_497),
        "a changed package passed the retained pin"
    );
    assert!(
        refused > 0 && refused < swept,
        "repinned: {refused} of {swept} changes refused"
    );
}

#[test]
fn no_prefix_of_the_package_translates() {
    let bytes = package();
    let prefixes: Vec<usize> = (0..bytes.len()).step_by(7).collect();
    let refused = prefixes
        .iter()
        .filter(|end| {
            matches!(
                translate(&bytes[..**end], package_digest(&bytes[..**end])),
                Err(TranslateError::Cbor(CborError::Truncated))
            )
        })
        .count();
    assert_eq!((prefixes.len(), refused), (1_497, 1_497));
}

//! The narrow translator, run on the real retained package.
//!
//! The fixture `fixtures/node-atom-read/single-executable-operation-package.hex` is Echo's retained
//! eleven-field file, copied unchanged from `crates/warp-core/tests/fixtures/edict-node-read/` at Echo
//! `dd8e2af1` (flyingrobots/echo#1052). Echo's fixture README records that its sources were produced by the
//! public compiler at [`COMPILER_COMMIT`] with Echo's ordered publication at [`ECHO_PUBLICATION_COMMIT`],
//! and that Echo's lowerer and verifier rebuilt the package with the target IR of compiler commit
//! `fe87531d`. `ten-field-package.hex` is the superseded package, kept only to show it is refused.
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
    decode, encode, encode_in_order, package_digest, translate, ArtifactVersions, BoundField,
    CarriedBound, Cbor, CborError, ClaimedBound, DeclaredCeilings, Event, GuardSite, Origin,
    Parameter, ReadSite, Refusal, TranslateError, Translation,
};
use crate::tariff::Tariff;
use crate::tests::{invocation, n, occ, program, region, step};

const PACKAGE_HEX: &str =
    include_str!("../fixtures/node-atom-read/single-executable-operation-package.hex");
/// SHA-256 of the 10,572 package bytes. (The hex file itself, 21,145 bytes with its newline, has SHA-256
/// `48bbbb2b8b5336e806866b64fbac6e3cf237fe1343844bca1e7c33786544529a`.)
const PACKAGE_SHA256: &str = "a38f1b6694a577d71ce7ff89903a8a014fd8670ab2367bc1f75b93a4d72c0e84";
/// Echo's pin for this package: its `echo.operation-package/v1` domain-framed digest.
const PACKAGE_PIN: &str = "8daf204e17c3dfd695043d009f15222aea2b3063164f867b9b5a22003ad7e4ed";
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
        (10_572, PACKAGE_SHA256, PACKAGE_PIN)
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

/// Sweep over a single-byte change at every seventh offset of the package (1,511 offsets; every offset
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
        (1_511, 1_511),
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
    assert_eq!((prefixes.len(), refused), (1_511, 1_511));
}

// The bound fields of the eleven-field package (Echo rulings C008 and C015, amendment A1).

const TEN_FIELD_HEX: &str = include_str!("../fixtures/node-atom-read/ten-field-package.hex");
/// The bound the retained package carries in both fields: `units` 1,048,584 under `ambyte-tariff/2`.
const CLAIMED_U: u64 = 1_048_584;

fn from_hex(digits: &str) -> Vec<u8> {
    digits
        .trim()
        .as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).expect("hex"), 16).expect("hex"))
        .collect()
}

fn map_mut(item: &mut Cbor) -> &mut Vec<(String, Cbor)> {
    match item {
        Cbor::Map(entries) => entries,
        other => panic!("not a map: {other:?}"),
    }
}

fn field_mut<'a>(item: &'a mut Cbor, key: &str) -> &'a mut Cbor {
    map_mut(item)
        .iter_mut()
        .find_map(|(k, v)| (k == key).then_some(v))
        .unwrap_or_else(|| panic!("no field {key}"))
}

/// Decode the CBOR embedded in the byte-string field `key`, edit it, and embed it again.
fn edit_embedded(item: &mut Cbor, key: &str, edit: impl FnOnce(&mut Cbor)) {
    let Cbor::Bytes(bytes) = field_mut(item, key) else {
        panic!("{key} is not embedded");
    };
    let mut inner = decode(bytes).expect("embedded CBOR");
    edit(&mut inner);
    *bytes = encode(&inner);
}

/// The one target IR intent of a decoded package.
fn edit_intent(package: &mut Cbor, edit: impl FnOnce(&mut Cbor)) {
    edit_embedded(package, "program", |program| {
        edit_embedded(program, "target_ir_artifact", |target| {
            let intents = map_mut(field_mut(target, "intents"));
            assert_eq!(intents.len(), 1, "one intent");
            edit(&mut intents[0].1);
        });
    });
}

/// The retained package, decoded, edited and encoded again canonically.
fn rebuilt(edit: impl FnOnce(&mut Cbor)) -> Vec<u8> {
    let mut root = decode(&package()).expect("the package decodes");
    edit(&mut root);
    encode(&root)
}

fn bound_item(units: u64, tariff: &str) -> Cbor {
    Cbor::Map(vec![
        ("units".to_owned(), Cbor::Uint(units)),
        ("tariff".to_owned(), Cbor::Text(tariff.to_owned())),
    ])
}

fn carried(units: u64) -> CarriedBound {
    CarriedBound {
        units,
        tariff: "ambyte-tariff/2".to_owned(),
    }
}

/// Translate under the bytes' own digest, so a refusal is the construct's and not a stale pin's.
fn repinned(bytes: &[u8]) -> Result<Translation, TranslateError> {
    translate(bytes, package_digest(bytes))
}

#[test]
fn the_test_encoder_reproduces_the_retained_bytes() {
    assert_eq!(rebuilt(|_| {}), package());
}

#[test]
fn retained_package_carries_the_bound_the_oracle_computes() {
    let translation = retained();
    assert_eq!(
        translation.claimed_bound,
        ClaimedBound {
            package: carried(CLAIMED_U),
            target_ir: carried(CLAIMED_U),
        }
    );
    let report = translation.bound_report(&published()).expect("bounded");
    assert_eq!(
        (report.computed, report.differences,),
        (carried(1_048_584), vec![])
    );
}

/// A package whose claimed bound differs from the oracle's: the oracle keeps its own `U` and reports each
/// differing field. Calibrated against a mutant that copies the claim (see the pull request).
#[test]
fn supplied_bound_cannot_change_the_calculated_bound() {
    let report = |bytes: &[u8]| {
        repinned(bytes)
            .expect("translates")
            .bound_report(&published())
            .expect("bounded")
    };
    let package_only = |units| {
        rebuilt(|root| *field_mut(root, "semantic_bound") = bound_item(units, "ambyte-tariff/2"))
    };
    let target_only = rebuilt(|root| {
        edit_intent(root, |intent| {
            *field_mut(intent, "semanticBound") = bound_item(CLAIMED_U - 1, "ambyte-tariff/2");
        });
    });
    let cases = [
        (package_only(CLAIMED_U + 1), vec![BoundField::Package]),
        (package_only(0), vec![BoundField::Package]),
        (package_only(u64::MAX), vec![BoundField::Package]),
        (target_only, vec![BoundField::TargetIr]),
    ];
    for (bytes, differs) in cases {
        let report = report(&bytes);
        assert_eq!(
            (report.agrees(), report.computed, report.differences),
            (false, carried(1_048_584), differs)
        );
    }
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn refused(refusal: Refusal) -> Result<Translation, TranslateError> {
    Err(TranslateError::Refused(refusal))
}

fn field_set(
    map: &str,
    missing: &[&str],
    extra: &[&str],
    found: usize,
    expected: usize,
) -> Refusal {
    Refusal::FieldSet {
        map: map.to_owned(),
        missing: names(missing),
        extra: names(extra),
        found,
        expected,
    }
}

#[test]
fn the_superseded_ten_field_package_is_refused() {
    assert_eq!(
        repinned(&from_hex(TEN_FIELD_HEX)),
        refused(field_set("package", &["semantic_bound"], &[], 10, 11))
    );
}

#[test]
fn a_package_carrying_only_one_bound_field_is_refused() {
    let without_package = rebuilt(|root| map_mut(root).retain(|(k, _)| k != "semantic_bound"));
    let without_target = rebuilt(|root| {
        edit_intent(root, |intent| {
            map_mut(intent).retain(|(k, _)| k != "semanticBound");
        });
    });
    let with_extra = rebuilt(|root| map_mut(root).push((n("unknown_field"), Cbor::Uint(0))));
    assert_eq!(
        [
            repinned(&without_package),
            repinned(&without_target),
            repinned(&with_extra)
        ],
        [
            refused(field_set("package", &["semantic_bound"], &[], 10, 11)),
            refused(field_set("target intent", &["semanticBound"], &[], 8, 9)),
            refused(field_set("package", &[], &["unknown_field"], 12, 11)),
        ]
    );
}

#[test]
fn a_bound_field_with_another_tariff_or_shape_is_refused() {
    let in_package = |bound: Cbor| rebuilt(|root| *field_mut(root, "semantic_bound") = bound);
    let in_target = |bound: Cbor| {
        rebuilt(|root| edit_intent(root, |intent| *field_mut(intent, "semanticBound") = bound))
    };
    let text_units = || {
        Cbor::Map(vec![
            (n("units"), Cbor::Text(n("1048584"))),
            (n("tariff"), Cbor::Text(n("ambyte-tariff/2"))),
        ])
    };
    let units_only = || Cbor::Map(vec![(n("units"), Cbor::Uint(CLAIMED_U))]);
    assert_eq!(
        [
            repinned(&in_package(bound_item(CLAIMED_U, "ambyte-tariff/3"))),
            repinned(&in_target(bound_item(CLAIMED_U, "ambyte-tariff/3"))),
            repinned(&in_package(text_units())),
            repinned(&in_target(text_units())),
            repinned(&in_package(units_only())),
            repinned(&in_target(units_only())),
        ],
        [
            refused(Refusal::UnsupportedTariff {
                field: BoundField::Package,
                found: n("ambyte-tariff/3")
            }),
            refused(Refusal::UnsupportedTariff {
                field: BoundField::TargetIr,
                found: n("ambyte-tariff/3")
            }),
            refused(Refusal::MalformedBound {
                field: BoundField::Package,
                part: n("units")
            }),
            refused(Refusal::MalformedBound {
                field: BoundField::TargetIr,
                part: n("units")
            }),
            refused(field_set("semantic_bound", &["tariff"], &[], 1, 2)),
            refused(field_set("semanticBound", &["tariff"], &[], 1, 2)),
        ]
    );
}

/// The retained package with its configuration declaring `graphReads` as `declaration`, and with the bound
/// fields named in `keep` kept.
fn graph_package(declaration: Cbor, keep: &[BoundField]) -> Vec<u8> {
    rebuilt(|root| {
        edit_embedded(root, "program", |program| {
            edit_embedded(program, "target_configuration_artifact", |configuration| {
                map_mut(configuration).push((n("graphReads"), declaration));
            });
        });
        if !keep.contains(&BoundField::Package) {
            map_mut(root).retain(|(k, _)| k != "semantic_bound");
        }
        if !keep.contains(&BoundField::TargetIr) {
            edit_intent(root, |intent| {
                map_mut(intent).retain(|(k, _)| k != "semanticBound");
            });
        }
    })
}

/// A well-formed `graphReads` declaration record, as Echo's decoder requires it.
fn graph_declaration() -> Cbor {
    Cbor::Map(vec![
        (n("maxEdgeScans"), Cbor::Uint(1)),
        (n("maxClosureNodes"), Cbor::Uint(1)),
        (n("maxClosureDepth"), Cbor::Uint(1)),
    ])
}

/// Amendment A1: a package whose configuration declares `graphReads` carries no bound. The declaration's
/// shape is checked before the graph rule, so a malformed declaration is never reported as a graph read.
#[test]
fn a_graph_read_package_with_a_bound_is_refused() {
    use BoundField::{Package, TargetIr};
    let carries = |fields: &[BoundField]| {
        refused(Refusal::GraphReadCarriesBound {
            fields: fields.to_vec(),
        })
    };
    assert_eq!(
        [
            repinned(&graph_package(graph_declaration(), &[Package, TargetIr])),
            repinned(&graph_package(graph_declaration(), &[TargetIr])),
            repinned(&graph_package(graph_declaration(), &[Package])),
            repinned(&graph_package(graph_declaration(), &[])),
            repinned(&graph_package(Cbor::Array(vec![]), &[])),
            repinned(&graph_package(Cbor::Array(vec![]), &[Package, TargetIr])),
        ],
        [
            carries(&[Package, TargetIr]),
            carries(&[TargetIr]),
            carries(&[Package]),
            refused(Refusal::GraphReads),
            refused(Refusal::MalformedGraphReads),
            refused(Refusal::MalformedGraphReads),
        ]
    );
}

/// The envelope and kinds are checked before the graph rule.
#[test]
fn a_graph_read_package_with_a_wrong_kind_is_refused_for_its_kind() {
    let bytes = {
        let graph = graph_package(graph_declaration(), &[]);
        let mut root = decode(&graph).expect("decodes");
        *field_mut(&mut root, "package_kind") = Cbor::Text(n("compiler-produced-bounded-read/v2"));
        encode(&root)
    };
    // The kind refusal is the translator's existing unsupported-construct error, not a graph refusal.
    assert!(matches!(
        repinned(&bytes),
        Err(TranslateError::Unsupported(_))
    ));
}

#[test]
fn a_package_with_a_nonempty_input_constraint_is_still_refused() {
    let bytes = rebuilt(|root| {
        edit_intent(root, |intent| {
            *field_mut(intent, "inputConstraints") = Cbor::Array(vec![Cbor::Uint(0)]);
        });
    });
    assert_eq!(
        repinned(&bytes),
        Err(TranslateError::Unsupported(n("input constraints")))
    );
}

/// Every text value `from` inside `item` replaced by `to`, map keys untouched.
fn rename_text(item: &mut Cbor, from: &str, to: &str) {
    match item {
        Cbor::Text(text) if text == from => *text = to.to_owned(),
        Cbor::Array(items) => items.iter_mut().for_each(|i| rename_text(i, from, to)),
        Cbor::Map(entries) => entries
            .iter_mut()
            .for_each(|(_, v)| rename_text(v, from, to)),
        _ => {}
    }
}

/// The one read step of the retained intent.
fn edit_read_step(package: &mut Cbor, edit: impl FnOnce(&mut Cbor)) {
    edit_intent(package, |intent| {
        let Cbor::Array(steps) = field_mut(intent, "steps") else {
            panic!("steps is not an array");
        };
        edit(&mut steps[0]);
    });
}

/// #465: a map whose keys are out of canonical order is refused, even inside an embedded artifact and
/// under a recomputed pin. Calibrated: without the order check the variant translates.
#[test]
fn a_package_with_a_noncanonical_key_order_is_refused() {
    let mut root = decode(&package()).expect("decodes");
    edit_embedded(&mut root, "program", |program| {
        let Cbor::Bytes(bytes) = field_mut(program, "target_configuration_artifact") else {
            panic!("configuration is not embedded");
        };
        let mut configuration = decode(bytes).expect("configuration decodes");
        map_mut(&mut configuration).reverse();
        *bytes = encode_in_order(&configuration);
    });
    assert_eq!(
        repinned(&encode(&root)),
        Err(TranslateError::Cbor(CborError::KeyOrder))
    );
}

/// #465: a lowering configuration under another `apiVersion` is refused. Calibrated: without the check the
/// variant translates and its bound agrees.
#[test]
fn a_lowering_configuration_with_another_api_version_is_refused() {
    let bytes = rebuilt(|root| {
        edit_embedded(root, "program", |program| {
            edit_embedded(program, "target_configuration_artifact", |configuration| {
                *field_mut(configuration, "apiVersion") =
                    Cbor::Text(n("echo.operation-lowering-configuration/v2"));
            });
        });
    });
    assert_eq!(
        repinned(&bytes),
        Err(TranslateError::Unsupported(n(
            "apiVersion is echo.operation-lowering-configuration/v2, expected \
             echo.operation-lowering-configuration/v1"
        )))
    );
}

/// #465: `obstructionFailures` must be the array of the four supported failures. Calibrated: without the
/// check every variant translates.
#[test]
fn a_read_step_with_malformed_obstruction_failures_is_refused() {
    let with = |failures: Cbor| {
        rebuilt(|root| {
            edit_read_step(root, |step| {
                *field_mut(step, "obstructionFailures") = failures;
            });
        })
    };
    let texts = |items: &[&str]| Cbor::Array(items.iter().map(|t| Cbor::Text(n(t))).collect());
    let not_array = TranslateError::Malformed(n("field obstructionFailures is not an array"));
    let not_text = TranslateError::Malformed(n("an obstruction failure is not text"));
    let not_arms = TranslateError::Malformed(n(
        "the obstruction failures are not the four obstruction arms",
    ));
    let [missing, required, mismatch, exceeded] = [
        "echo.atom-missing/v1",
        "echo.atom-required/v1",
        "echo.atom-type-mismatch/v1",
        "echo.atom-byte-bound-exceeded/v1",
    ];
    let cases = [
        (Cbor::Uint(0), not_array),
        (Cbor::Array(vec![Cbor::Uint(0)]), not_text),
        (texts(&[missing, required, mismatch]), not_arms.clone()),
        (
            texts(&[missing, required, mismatch, mismatch]),
            not_arms.clone(),
        ),
        (
            texts(&[missing, required, mismatch, exceeded, "echo.other/v1"]),
            not_arms,
        ),
    ];
    for (failures, error) in cases {
        assert_eq!(repinned(&with(failures)), Err(error));
    }
    // Any order of the four is the same declaration.
    assert!(repinned(&with(texts(&[missing, required, mismatch, exceeded]))).is_ok());
}

/// #465: a read binding named like a generated parameter is refused rather than shadowing it. Calibrated:
/// without the check the variant translates and its guard compares the read with itself.
#[test]
fn a_read_binding_that_collides_with_a_generated_name_is_refused() {
    for generated in [
        "arg.0.expected",
        "arg.0.address",
        "replaceRange.require.0/predicate",
    ] {
        let bytes = rebuilt(|root| {
            edit_embedded(root, "program", |program| {
                edit_embedded(program, "target_ir_artifact", |target| {
                    rename_text(target, "local.0", generated);
                });
            });
        });
        assert_eq!(
            repinned(&bytes),
            refused(Refusal::NameCollision { name: n(generated) }),
            "binding {generated}"
        );
    }
}

/// The retained package with a second requirement, `replaceRange.require.1`, ordered last: a copy of the
/// first whose left operand is the local `local`, so it compares that local with the field `expected`.
fn with_second_requirement(local: &str) -> Vec<u8> {
    rebuilt(|root| {
        edit_intent(root, |intent| {
            let Cbor::Array(requirements) = field_mut(intent, "requirements") else {
                panic!("requirements is not an array");
            };
            assert_eq!(requirements.len(), 1, "one retained requirement");
            let mut second = requirements[0].clone();
            *field_mut(&mut second, "id") = Cbor::Text(n("replaceRange.require.1"));
            *field_mut(field_mut(&mut second, "predicate"), "left") = Cbor::Map(vec![
                (n("kind"), Cbor::Text(n("local"))),
                (n("ref"), Cbor::Map(vec![(n("id"), Cbor::Text(n(local)))])),
            ]);
            requirements.push(second);
            let Cbor::Array(order) = field_mut(intent, "executionOrder") else {
                panic!("executionOrder is not an array");
            };
            order.push(Cbor::Text(n("replaceRange.require.1")));
        });
    })
}

/// #377: a guard step of the plan has the empty name and yields no value, so the local `""` names nothing.
#[test]
fn local_operand_naming_a_guard_step_is_refused() {
    assert_eq!(
        repinned(&with_second_requirement("")),
        Err(TranslateError::Unsupported(n(
            "local  is not an earlier read"
        )))
    );
}

/// #377: `<id>/predicate` is the translator's own name for a comparison. A target IR requirement binds no
/// local, so an artifact operand that spells the name is refused.
#[test]
fn local_operand_naming_an_earlier_predicate_is_refused() {
    assert_eq!(
        repinned(&with_second_requirement("replaceRange.require.0/predicate")),
        Err(TranslateError::Unsupported(n(
            "local replaceRange.require.0/predicate is not an earlier read"
        )))
    );
}

#[test]
fn local_operand_naming_nothing_is_refused() {
    assert_eq!(
        repinned(&with_second_requirement("local.9")),
        Err(TranslateError::Unsupported(n(
            "local local.9 is not an earlier read"
        )))
    );
}

/// #377, positive control: the same package with the second operand naming the read translates, so the
/// refusals above are the operand's and not the second requirement's.
#[test]
fn local_operand_naming_a_read_binding_is_accepted() {
    let translation = repinned(&with_second_requirement("local.0")).expect("translates");
    let (first, second) = (
        "replaceRange.require.0/predicate",
        "replaceRange.require.1/predicate",
    );
    let compare = || Op::Cmp(CmpOp::Eq, n("local.0"), n("arg.0.expected"));
    let read = Op::ReadAtom {
        address: n("arg.0.address"),
        max_bytes: DECLARED_MAX,
    };
    let expected = region(
        vec![
            step(1, "local.0", read),
            step(2, first, compare()),
            step(3, "", Op::Require(n(first))),
            step(4, second, compare()),
            step(5, "", Op::Require(n(second))),
        ],
        Some("local.0"),
    );
    assert_eq!(translation.plan.body, expected);
    // bound: read 5 + 1,048,576 = 1,048,581, then two of cmp 2 + require 1: 1,048,587
    assert_eq!(
        admit(&translation.plan, published()).static_bound(),
        1_048_587
    );
}

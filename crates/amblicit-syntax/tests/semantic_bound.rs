//! The compiler's semantic bound `U` for the v0 typed-read shape.
//!
//! Boundary: the public compiler API `typed_read_semantic_bound`, over the
//! compiler's own representation (a Core module's type table and one Target IR
//! intent). Expected values come from the specification and Echo's ruling C008,
//! never from a run:
//!
//! - prices: `ambyte-tariff/2`, `docs/design/ambyte-tariff-2-decision.md`
//!   Table 2 (typed atom read bounded by `5 + M`; `Cmp` 2; `Require` 1);
//! - the retained program's sum: the same document, Table 4, and ruling C008
//!   Table 54: `(5 + 1,048,576) + 2 + 1`;
//! - overflow locations: ruling C008 Table 53, which adds the read, the
//!   comparison and the guard as three events in `executionOrder`;
//! - refusals: ruling C008's domain check D1 to D7 and its list of the
//!   calculator's first tests.

use std::collections::BTreeMap;

use amblicit_syntax::{
    typed_read_semantic_bound, BoundDomainRule, ChargedEvent, CompareOp, CompilerErrorKind,
    CoreBudget, CoreExpr, CoreImport, CoreImportKind, CoreModule, CoreObstructionArm,
    CoreObstructionReason, CorePredicate, CoreType, CoreValue, InputConstraint,
    InputConstraintSource, LocalRef, ResourceRef, SemanticBoundError, TargetIrBranchEntry,
    TargetIrExternalActionRequest, TargetIrIntent, TargetIrOrderEntry, TargetIrPureBinding,
    TargetIrRequireFailure, TargetIrRequirement, TargetIrStep, CORE_API_VERSION,
};

/// `ambyte-tariff/2`, Table 2: the typed atom read's lookup fee `a`.
const READ_LOOKUP: u64 = 5;
/// `ambyte-tariff/2`, Table 2: the price `b` of one payload byte.
const READ_PER_BYTE: u64 = 1;
/// `ambyte-oracle-tariff/1` price kept by `ambyte-tariff/2`: one comparison.
const CMP: u64 = 2;
/// `ambyte-oracle-tariff/1` price kept by `ambyte-tariff/2`: one guard.
const REQUIRE: u64 = 1;
/// The `max` of `jedit.text@1.FactBytes` in the retained package (ruling C008,
/// "Worked sum for the retained program").
const RETAINED_M: u64 = 1_048_576;

const READ_TYPE: &str = "jedit.text@1.FactBytes";
const READ_INTRINSIC: &str = "echo.dpo@1.node-atom-read";
const STEP_ID: &str = "replaceRange.step.0";
const REQUIRE_ID: &str = "replaceRange.require.0";

/// Spec Section L2 written out by hand: the read's `a + b × M`, then the
/// comparison, then the guard, each by checked addition.
fn hand_recurrence(max: u64) -> Option<u64> {
    let read = READ_PER_BYTE.checked_mul(max)?.checked_add(READ_LOOKUP)?;
    read.checked_add(CMP)?.checked_add(REQUIRE)
}

fn local(id: &str, alpha_name: &str, ty: &str) -> LocalRef {
    LocalRef {
        id: id.to_owned(),
        alpha_name: alpha_name.to_owned(),
        ty: ty.to_owned(),
    }
}

fn input() -> CoreExpr {
    CoreExpr::Local {
        reference: local("arg.0", "$arg0", "jedit.text.replace_range@1.Input"),
    }
}

fn input_field(field: &str) -> CoreExpr {
    CoreExpr::Field {
        base: Box::new(input()),
        field: field.to_owned(),
    }
}

fn read_binding() -> CoreExpr {
    CoreExpr::Local {
        reference: local("local.0", "$local0", READ_TYPE),
    }
}

fn types(max: u64) -> CoreModule {
    CoreModule {
        api_version: CORE_API_VERSION.to_owned(),
        coordinate: "jedit.text.replace_range@1".to_owned(),
        // The retained Core imports the lawpack that owns its read type
        // (ruling V2 qualifies `jedit.text@1.FactBytes` by this import).
        imports: vec![CoreImport {
            kind: CoreImportKind::Lawpack,
            resource: ResourceRef {
                coordinate: "jedit.text@1".to_owned(),
                digest: Some(format!("sha256:{}", "1".repeat(64))),
            },
            alias: None,
        }],
        types: BTreeMap::from([(READ_TYPE.to_owned(), CoreType::Bytes { min: None, max })]),
        functions: BTreeMap::new(),
        intents: BTreeMap::new(),
        required_core_capabilities: Vec::new(),
    }
}

/// The retained package's read failure mappings, read from Echo's fixture
/// `single-executable-operation-package.hex`: each runtime failure maps to an
/// argument-free call naming an obstruction coordinate.
const RETAINED_ARMS: [(&str, &str, &str); 4] = [
    (
        "echo.atom-byte-bound-exceeded/v1",
        "obstruction.2",
        "text.FactMalformed",
    ),
    ("echo.atom-missing/v1", "obstruction.0", "text.FactMissing"),
    (
        "echo.atom-required/v1",
        "obstruction.1",
        "text.FactMalformed",
    ),
    (
        "echo.atom-type-mismatch/v1",
        "obstruction.3",
        "text.FactMalformed",
    ),
];

fn coordinate_call(callee: &str, args: Vec<CoreExpr>) -> CoreExpr {
    CoreExpr::Call {
        callee: callee.to_owned(),
        type_args: Vec::new(),
        args,
    }
}

fn arm(binder: &str, value: CoreExpr) -> CoreObstructionArm {
    CoreObstructionArm {
        binder: local(
            binder,
            &format!("${}", binder.replace('.', "")),
            "jedit.text@1.FactAddress",
        ),
        value,
        payload: BTreeMap::new(),
    }
}

/// The retained program's read step, with its real failure table and arms.
fn read_step(id: &str) -> TargetIrStep {
    TargetIrStep {
        id: id.to_owned(),
        binding: local("local.0", "$local0", READ_TYPE),
        effect: "text.readFact".to_owned(),
        target_intrinsic: READ_INTRINSIC.to_owned(),
        input: input_field("address"),
        obstruction_failures: RETAINED_ARMS
            .iter()
            .map(|(failure, _, _)| (*failure).to_owned())
            .collect(),
        obstruction_arms: RETAINED_ARMS
            .iter()
            .map(|(failure, binder, callee)| {
                (
                    (*failure).to_owned(),
                    arm(binder, coordinate_call(callee, Vec::new())),
                )
            })
            .collect(),
    }
}

fn equality(left: CoreExpr, right: CoreExpr) -> CorePredicate {
    CorePredicate::Compare {
        op: CompareOp::Eq,
        left,
        right,
    }
}

fn requirement(predicate: CorePredicate) -> TargetIrRequirement {
    TargetIrRequirement {
        id: REQUIRE_ID.to_owned(),
        predicate,
        on_failure: TargetIrRequireFailure::Terminal {
            reason: CoreObstructionReason {
                kind: "text.BasisNotCanonical".to_owned(),
                payload: BTreeMap::new(),
            },
        },
    }
}

fn order(ids: &[&str]) -> Vec<TargetIrOrderEntry> {
    ids.iter()
        .map(|id| TargetIrOrderEntry::Instruction((*id).to_owned()))
        .collect()
}

/// The retained `node-atom-read` program's shape (ruling C008, Table 54): read
/// `local.0`, require `local.0 == arg.0.expected`, return `local.0`. Every value,
/// ceilings included, is the decoded Target IR of the retained package.
fn retained() -> TargetIrIntent {
    TargetIrIntent {
        operation_profile: "continuum.profile.read-only/v1".to_owned(),
        execution_order: Some(order(&[STEP_ID, REQUIRE_ID])),
        basis: Some(CoreExpr::Field {
            base: Box::new(input_field("address")),
            field: "nodeId".to_owned(),
        }),
        input_constraints: Vec::new(),
        core_evaluation_budget: CoreBudget {
            max_steps: 1_048_576,
            max_allocated_bytes: 16_777_216,
            max_output_bytes: 8_388_608,
        },
        pure_bindings: Vec::new(),
        requirements: vec![requirement(equality(
            read_binding(),
            input_field("expected"),
        ))],
        steps: vec![read_step(STEP_ID)],
        external_action_requests: Vec::new(),
        result: read_binding(),
        semantic_bound: None,
        effect_bound: None,
        effect_keys: None,
    }
}

fn bound(intent: &TargetIrIntent, max: u64) -> Result<u64, SemanticBoundError> {
    typed_read_semantic_bound(&types(max), intent)
}

fn unsupported(rule: BoundDomainRule) -> Result<u64, SemanticBoundError> {
    Err(SemanticBoundError::UnsupportedConstruct { rule })
}

#[test]
fn node_atom_read_bound_is_1_048_584() {
    // ambyte-tariff/2 Table 4 and ruling C008 Table 54: (5 + 1,048,576) + 2 + 1.
    let expected = (READ_LOOKUP + READ_PER_BYTE * RETAINED_M) + CMP + REQUIRE;
    assert_eq!(expected, 1_048_584);
    assert_eq!(bound(&retained(), RETAINED_M), Ok(expected));
}

#[test]
fn table_53_rows_hold_at_the_calculator() {
    // Ruling C008 Table 53, row by row.
    let ceiling = u64::MAX; // 2^64 - 1
    let rows: [(u64, Result<u64, SemanticBoundError>); 4] = [
        (0, Ok(READ_LOOKUP + CMP + REQUIRE)),
        (RETAINED_M, Ok(1_048_584)),
        (ceiling - 8, Ok(ceiling)), // 2^64 - 9
        (
            ceiling - 7, // 2^64 - 8
            Err(SemanticBoundError::Overflow {
                event: ChargedEvent::Guard,
            }),
        ),
    ];
    for (max, expected) in rows {
        assert_eq!(bound(&retained(), max), expected, "M = {max}");
    }
    for max in [ceiling - 6, ceiling - 5] {
        // 2^64 - 7 and 2^64 - 6
        assert_eq!(
            bound(&retained(), max),
            Err(SemanticBoundError::Overflow {
                event: ChargedEvent::Comparison
            }),
            "M = {max}"
        );
    }
    for max in (ceiling - 4)..=ceiling {
        // 2^64 - 5 to 2^64 - 1
        assert_eq!(
            bound(&retained(), max),
            Err(SemanticBoundError::Overflow {
                event: ChargedEvent::TypedAtomRead
            }),
            "M = {max}"
        );
    }
}

#[test]
fn bound_agrees_with_the_hand_recurrence_across_m() {
    let mut samples: Vec<u64> = (0..=64).map(|shift| 1u64 << shift.min(63)).collect();
    samples.extend((0..=16).map(|back| u64::MAX - back));
    samples.extend([0, 1, 7, 8, 9, 67_108_864, RETAINED_M - 1, RETAINED_M + 1]);
    for max in samples {
        assert_eq!(
            bound(&retained(), max).ok(),
            hand_recurrence(max),
            "M = {max}"
        );
    }
}

#[test]
fn bound_follows_m_and_not_the_ceilings() {
    let base = bound(&retained(), RETAINED_M);
    let ceilings: [fn(&mut CoreBudget); 3] = [
        |budget| budget.max_steps = 1,
        |budget| budget.max_allocated_bytes = u64::MAX,
        |budget| budget.max_output_bytes = 0,
    ];
    for change in ceilings {
        let mut intent = retained();
        change(&mut intent.core_evaluation_budget);
        assert_eq!(bound(&intent, RETAINED_M), base);
    }
    assert_eq!(
        bound(&retained(), RETAINED_M + 1),
        Ok(1_048_584 + READ_PER_BYTE)
    );
    assert_eq!(
        bound(&retained(), RETAINED_M - 1),
        Ok(1_048_584 - READ_PER_BYTE)
    );
}

#[test]
fn a_second_read_nothing_compares_is_unsupported() {
    // The domain is N reads each compared once (and of distinct atoms); a
    // second read of the same address with no requirement of its own is not.
    let mut intent = retained();
    intent.steps.push(read_step("replaceRange.step.1"));
    intent.execution_order = Some(order(&[STEP_ID, "replaceRange.step.1", REQUIRE_ID]));
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::OneEqualityRequirement)
    );
}

#[test]
fn a_constant_operand_is_unsupported() {
    let mut intent = retained();
    intent.requirements = vec![requirement(equality(
        read_binding(),
        CoreExpr::Const(CoreValue::Bytes(b"text".to_vec())),
    ))];
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::Operands)
    );
}

#[test]
fn control_expressions_as_operands_are_unsupported() {
    let if_operand = CoreExpr::If {
        predicate: Box::new(CorePredicate::True),
        then_value: Box::new(input_field("expected")),
        else_value: Box::new(input_field("expected")),
    };
    let match_operand = CoreExpr::Match {
        scrutinee: Box::new(input_field("choice")),
        arms: Vec::new(),
    };
    let fold_operand = CoreExpr::Fold {
        initial: Box::new(input_field("expected")),
        step: "step".to_owned(),
        bound: 1,
        state_type: READ_TYPE.to_owned(),
    };
    for operand in [if_operand, match_operand, fold_operand] {
        let mut intent = retained();
        intent.requirements = vec![requirement(equality(read_binding(), operand))];
        assert_eq!(
            bound(&intent, RETAINED_M),
            unsupported(BoundDomainRule::Operands)
        );
    }
}

#[test]
fn control_entries_in_the_order_are_unsupported() {
    let mut intent = retained();
    intent.execution_order = Some(vec![
        TargetIrOrderEntry::Instruction(STEP_ID.to_owned()),
        TargetIrOrderEntry::Branch(TargetIrBranchEntry {
            id: "replaceRange.branch.0".to_owned(),
            predicate: CorePredicate::True,
            then_entries: vec![TargetIrOrderEntry::Instruction(REQUIRE_ID.to_owned())],
            else_entries: Vec::new(),
        }),
    ]);
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::Order)
    );
}

#[test]
fn a_comparison_other_than_equality_is_unsupported() {
    let mut intent = retained();
    intent.requirements = vec![requirement(CorePredicate::Compare {
        op: CompareOp::Ne,
        left: read_binding(),
        right: input_field("expected"),
    })];
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::OneEqualityRequirement)
    );
}

#[test]
fn the_requirement_before_the_read_is_unsupported() {
    for ids in [&[REQUIRE_ID, STEP_ID][..], &[STEP_ID][..]] {
        let mut intent = retained();
        intent.execution_order = Some(order(ids));
        assert_eq!(
            bound(&intent, RETAINED_M),
            unsupported(BoundDomainRule::Order)
        );
    }
    let mut legacy = retained();
    legacy.execution_order = None;
    assert_eq!(
        bound(&legacy, RETAINED_M),
        unsupported(BoundDomainRule::Order)
    );
}

#[test]
fn a_nonempty_input_constraint_is_unsupported() {
    let mut intent = retained();
    intent.input_constraints = vec![InputConstraint {
        coordinate: "jedit.text@1.ReplaceRange.where.0".to_owned(),
        source: InputConstraintSource::Where,
        predicate: CorePredicate::True,
    }];
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::NoInputConstraints)
    );
}

#[test]
fn extra_intent_tables_are_unsupported() {
    let mut bindings = retained();
    bindings.pure_bindings = vec![TargetIrPureBinding {
        id: "replaceRange.binding.0".to_owned(),
        binding: local("local.1", "copy", READ_TYPE),
        value: input_field("expected"),
        failure_arms: BTreeMap::new(),
    }];
    let mut actions = retained();
    actions.external_action_requests = vec![external_action()];
    for intent in [bindings, actions] {
        assert_eq!(
            bound(&intent, RETAINED_M),
            unsupported(BoundDomainRule::IntentFields)
        );
    }
}

#[test]
fn a_read_that_is_not_a_bounded_node_atom_read_is_unsupported() {
    let mut other_intrinsic = retained();
    "echo.dpo@1.outgoing-edge-read".clone_into(&mut other_intrinsic.steps[0].target_intrinsic);
    assert_eq!(
        bound(&other_intrinsic, RETAINED_M),
        unsupported(BoundDomainRule::OneRead)
    );
    let mut unknown_type = types(RETAINED_M);
    unknown_type.types = BTreeMap::from([(
        READ_TYPE.to_owned(),
        CoreType::String {
            max: RETAINED_M,
            canonical: "raw-utf8".to_owned(),
        },
    )]);
    assert_eq!(
        typed_read_semantic_bound(&unknown_type, &retained()),
        unsupported(BoundDomainRule::OneRead)
    );
}

#[test]
fn a_result_or_basis_outside_the_domain_is_unsupported() {
    let mut result = retained();
    result.result = input_field("expected");
    let mut basis = retained();
    basis.basis = None;
    let mut constant_basis = retained();
    constant_basis.basis = Some(CoreExpr::Const(CoreValue::Null));
    for intent in [result, basis, constant_basis] {
        assert_eq!(
            bound(&intent, RETAINED_M),
            unsupported(BoundDomainRule::ResultAndBasis)
        );
    }
}

#[test]
fn refusals_become_invalid_bound_compiler_errors() {
    let span = amblicit_syntax::Span { start: 0, end: 0 };
    let cases = [
        (
            SemanticBoundError::Overflow {
                event: ChargedEvent::Guard,
            },
            "Overflow",
        ),
        (
            SemanticBoundError::MissingPrice {
                event: ChargedEvent::Comparison,
            },
            "MissingPrice",
        ),
        (
            SemanticBoundError::UnsupportedConstruct {
                rule: BoundDomainRule::Order,
            },
            "UnsupportedConstruct",
        ),
    ];
    for (refusal, subreason) in cases {
        let error = refusal.to_compiler_error(span);
        assert_eq!(error.kind, CompilerErrorKind::InvalidBound);
        assert!(error.message.contains(subreason), "{}", error.message);
    }
}

#[test]
fn compiler_bound_agrees_with_the_reference_oracle() {
    // Independence check: the oracle translates Echo's retained package with
    // its own decoder and computes its own static bound; the compiler computes
    // U from its own representation. Neither value is derived from the other.
    let hex = include_str!(
        "../../ambyte-oracle/src/tests/fixtures/node-atom-read/single-executable-operation-package.hex"
    );
    let package: Vec<u8> = hex
        .trim()
        .as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect();
    let pin = ambyte_oracle::package::package_digest(&package);
    let translation = ambyte_oracle::package::translate(&package, pin).unwrap();
    let oracle = ambyte_oracle::static_bound::program_bound(
        &translation.plan,
        &ambyte_oracle::tariff::Tariff::ambyte_v2(),
    )
    .unwrap();
    assert_eq!(bound(&retained(), RETAINED_M), Ok(oracle.charge));
}

fn external_action() -> TargetIrExternalActionRequest {
    let resource = amblicit_syntax::ResourceRef {
        coordinate: "example.action@1".to_owned(),
        digest: None,
    };
    TargetIrExternalActionRequest {
        id: "replaceRange.action.0".to_owned(),
        binding: local("local.2", "action", "example.Action"),
        operation: resource.clone(),
        input_type: "example.Input".to_owned(),
        settlement_type: "example.Settlement".to_owned(),
        input_schema: resource.clone(),
        settlement_schema: resource.clone(),
        input: input_field("expected"),
        authority_scope: input_field("expected"),
        basis: input_field("basis"),
        budget: amblicit_syntax::CoreExternalActionBudget {
            max_settlement_bytes: input_field("limit"),
            max_attempts: input_field("attempts"),
        },
        reconciliation_law: resource,
    }
}

fn with_read(change: impl FnOnce(&mut TargetIrStep)) -> TargetIrIntent {
    let mut intent = retained();
    change(&mut intent.steps[0]);
    intent
}

fn replace_arm_value(value: CoreExpr) -> TargetIrIntent {
    with_read(|read| {
        let arm = read
            .obstruction_arms
            .get_mut("echo.atom-missing/v1")
            .expect("retained arm");
        arm.value = value;
    })
}

#[test]
fn the_retained_failure_mappings_carry_no_charge() {
    // The main fixture carries the retained package's four mappings.
    assert_eq!(read_step(STEP_ID).obstruction_arms.len(), 4);
    assert_eq!(bound(&retained(), RETAINED_M), Ok(1_048_584));
}

#[test]
fn an_arm_holding_a_fold_is_unsupported() {
    let intent = replace_arm_value(CoreExpr::Fold {
        initial: Box::new(input_field("expected")),
        step: "text.step".to_owned(),
        bound: 1_000,
        state_type: READ_TYPE.to_owned(),
    });
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::ReadObstructions)
    );
}

#[test]
fn an_arm_holding_an_if_is_unsupported() {
    let intent = replace_arm_value(CoreExpr::If {
        predicate: Box::new(CorePredicate::True),
        then_value: Box::new(coordinate_call("text.FactMissing", Vec::new())),
        else_value: Box::new(coordinate_call("text.FactMalformed", Vec::new())),
    });
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::ReadObstructions)
    );
}

#[test]
fn an_arm_calling_with_computed_arguments_is_unsupported() {
    let computed = coordinate_call("text.heavy", vec![input_field("expected")]);
    let typed = CoreExpr::Call {
        callee: "text.FactMissing".to_owned(),
        type_args: vec![READ_TYPE.to_owned()],
        args: Vec::new(),
    };
    for value in [computed, typed] {
        assert_eq!(
            bound(&replace_arm_value(value), RETAINED_M),
            unsupported(BoundDomainRule::ReadObstructions)
        );
    }
}

/// Ruling V1 (flyingrobots/amblicit#394, flyingrobots/echo#1100): the
/// calculation does not validate the read's `obstructionFailures` list. With
/// the read type and the coordinate-only arms fixed, a reversed, duplicated or
/// unmatched list changes no charged event, so the bound is the retained one.
/// (This test replaced `an_inconsistent_failure_table_is_unsupported`, which
/// expected `ReadObstructions` for these mutations.)
#[test]
fn the_obstruction_failure_list_is_not_validated() {
    let reversed = with_read(|read| read.obstruction_failures.reverse());
    let duplicated = with_read(|read| {
        read.obstruction_failures
            .push("echo.atom-missing/v1".to_owned());
    });
    let unmatched_entry = with_read(|read| {
        read.obstruction_failures
            .push("echo.unmatched/v1".to_owned());
    });
    let arm_without_entry = with_read(|read| {
        read.obstruction_failures
            .retain(|f| f != "echo.atom-missing/v1");
    });
    let entry_without_arm = with_read(|read| {
        read.obstruction_arms.remove("echo.atom-missing/v1");
    });
    for (name, intent) in [
        ("reversed", reversed),
        ("duplicated", duplicated),
        ("unmatched entry", unmatched_entry),
        ("arm without entry", arm_without_entry),
        ("entry without arm", entry_without_arm),
    ] {
        assert_eq!(
            bound(&intent, RETAINED_M),
            bound(&retained(), RETAINED_M),
            "{name}"
        );
    }
}

/// The consuming Core's coordinate, `C` in ruling V2.
const CONSUMER: &str = "jedit.text.replace_range@1";

/// One row of the V2 lookup matrix: name, read type text, imports, type
/// table entries and the expected result.
type MatrixRow<'a> = (
    &'a str,
    String,
    Vec<&'a str>,
    Vec<(&'a str, CoreType)>,
    Result<u64, SemanticBoundError>,
);

/// A Core module importing `imports` whose type table is exactly `entries`.
fn table(imports: &[&str], entries: &[(&str, CoreType)]) -> CoreModule {
    let mut core = types(RETAINED_M);
    core.imports = imports
        .iter()
        .map(|coordinate| CoreImport {
            kind: CoreImportKind::Lawpack,
            resource: ResourceRef {
                coordinate: (*coordinate).to_owned(),
                digest: Some(format!("sha256:{}", "1".repeat(64))),
            },
            alias: None,
        })
        .collect();
    core.types = entries
        .iter()
        .map(|(key, ty)| ((*key).to_owned(), ty.clone()))
        .collect();
    core
}

fn bytes(max: u64) -> CoreType {
    CoreType::Bytes { min: None, max }
}

/// `ambyte-tariff/2`: `(5 + M) + 2 + 1`.
const fn priced(max: u64) -> u64 {
    READ_LOOKUP + READ_PER_BYTE * max + CMP + REQUIRE
}

/// Ruling V2 (flyingrobots/amblicit#394): the lookup matrix, with the rows of
/// Echo's calculation's matrix (`echo-edict-semantic-bound`, `92bc7220`). A
/// bound is carried only for (1) a name with no `.` that the table defines,
/// while it does not define `C.X`, or (2) `D.N` for exactly one imported `D`
/// other than `C`, an exact key; in both, `Bytes` with
/// `max` and no `min`. The Core imports `jedit.text@1`, as the retained one
/// does. A Core `Bytes` record with an extra field cannot be represented in
/// the compiler's typed Core (`CoreType::Bytes` has exactly `min` and `max`);
/// a `String` record stands for "another definition".
#[allow(
    clippy::too_many_lines,
    reason = "one table keeps the whole matrix reviewable"
)]
#[test]
fn the_read_type_lookup_matrix_of_ruling_v2() {
    let lawpack = ["jedit.text@1"];
    let c_local = format!("{CONSUMER}.Local");
    let c_retained = format!("{CONSUMER}.{READ_TYPE}");
    let refused = unsupported(BoundDomainRule::OneRead);
    let rows: Vec<MatrixRow<'_>> = vec![
        (
            "unqualified, one key",
            "Local".into(),
            lawpack.to_vec(),
            vec![("Local", bytes(9))],
            Ok(priced(9)),
        ),
        (
            "unqualified, both keys",
            "Local".into(),
            lawpack.to_vec(),
            vec![("Local", bytes(9)), (c_local.as_str(), bytes(9))],
            refused,
        ),
        (
            "qualified with C, relative key only",
            c_local.clone(),
            lawpack.to_vec(),
            vec![("Local", bytes(9))],
            refused,
        ),
        (
            "qualified with C, full key only",
            c_local.clone(),
            lawpack.to_vec(),
            vec![(c_local.as_str(), bytes(9))],
            refused,
        ),
        (
            "qualified with C, both keys",
            c_local.clone(),
            lawpack.to_vec(),
            vec![("Local", bytes(7)), (c_local.as_str(), bytes(1))],
            refused,
        ),
        (
            "full key only, unqualified text",
            "Local".into(),
            lawpack.to_vec(),
            vec![(c_local.as_str(), bytes(9))],
            refused,
        ),
        (
            "inline Bytes<max=7>",
            "Bytes<max=7>".into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "inline Bytes<exact=0>",
            "Bytes<exact=0>".into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "inline Bytes<exact=7>",
            "Bytes<exact=7>".into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "inline Bytes<min=0,max=7>",
            "Bytes<min=0,max=7>".into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "inline Bytes<min=1,max=7>",
            "Bytes<min=1,max=7>".into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "explicit min 0",
            "Local".into(),
            lawpack.to_vec(),
            vec![(
                "Local",
                CoreType::Bytes {
                    min: Some(0),
                    max: 9,
                },
            )],
            refused,
        ),
        (
            "another definition (a String record)",
            "Local".into(),
            lawpack.to_vec(),
            vec![(
                "Local",
                CoreType::String {
                    max: 9,
                    canonical: "raw-utf8".to_owned(),
                },
            )],
            refused,
        ),
        (
            "the retained external key",
            READ_TYPE.into(),
            lawpack.to_vec(),
            vec![(READ_TYPE, bytes(RETAINED_M))],
            Ok(1_048_584),
        ),
        (
            "a qualified key whose coordinate the Core does not import",
            "other.lib@1.Bytes8".into(),
            lawpack.to_vec(),
            vec![("other.lib@1.Bytes8", bytes(8))],
            refused,
        ),
        (
            "the retained external key also defined under C",
            READ_TYPE.into(),
            lawpack.to_vec(),
            vec![
                (READ_TYPE, bytes(RETAINED_M)),
                (c_retained.as_str(), bytes(1)),
            ],
            Ok(1_048_584),
        ),
        (
            "the retained key without the import",
            READ_TYPE.into(),
            vec![],
            vec![(READ_TYPE, bytes(RETAINED_M))],
            refused,
        ),
        (
            "external, not a table key",
            READ_TYPE.into(),
            lawpack.to_vec(),
            vec![],
            refused,
        ),
        (
            "two imports could qualify",
            "a@1.b.T".into(),
            vec!["a@1", "a@1.b"],
            vec![("a@1.b.T", bytes(7))],
            refused,
        ),
        // Ruling V2's both-key restriction concerns only the local pair
        // `T` and `C.T` (case 1); an external key stays priced.
        (
            "external key; its name also defined unqualified and under C",
            READ_TYPE.into(),
            lawpack.to_vec(),
            vec![
                (READ_TYPE, bytes(RETAINED_M)),
                ("FactBytes", bytes(7)),
                ("jedit.text.replace_range@1.FactBytes", bytes(9)),
            ],
            Ok(1_048_584),
        ),
        // The reserved wire spelling of the external-request constructor,
        // with an import that would otherwise qualify it.
        (
            "reserved edict.external-action.request/v1, with a qualifying import",
            "edict.external-action.request/v1".into(),
            vec!["jedit.text@1", "edict.external-action"],
            vec![("edict.external-action.request/v1", bytes(7))],
            refused,
        ),
        // Intrinsic and reserved bare constructor names are never a named
        // read type, even with a table entry under that name (the language
        // specification's `named-ref`; `is_named_core_type_reference`).
        (
            "reserved Bool",
            "Bool".into(),
            lawpack.to_vec(),
            vec![("Bool", bytes(7))],
            refused,
        ),
        (
            "reserved Unit",
            "Unit".into(),
            lawpack.to_vec(),
            vec![("Unit", bytes(7))],
            refused,
        ),
        (
            "reserved I8",
            "I8".into(),
            lawpack.to_vec(),
            vec![("I8", bytes(7))],
            refused,
        ),
        (
            "reserved I16",
            "I16".into(),
            lawpack.to_vec(),
            vec![("I16", bytes(7))],
            refused,
        ),
        (
            "reserved I32",
            "I32".into(),
            lawpack.to_vec(),
            vec![("I32", bytes(7))],
            refused,
        ),
        (
            "reserved I64",
            "I64".into(),
            lawpack.to_vec(),
            vec![("I64", bytes(7))],
            refused,
        ),
        (
            "reserved U8",
            "U8".into(),
            lawpack.to_vec(),
            vec![("U8", bytes(7))],
            refused,
        ),
        (
            "reserved U16",
            "U16".into(),
            lawpack.to_vec(),
            vec![("U16", bytes(7))],
            refused,
        ),
        (
            "reserved U32",
            "U32".into(),
            lawpack.to_vec(),
            vec![("U32", bytes(7))],
            refused,
        ),
        (
            "reserved U64",
            "U64".into(),
            lawpack.to_vec(),
            vec![("U64", bytes(7))],
            refused,
        ),
        (
            "reserved String",
            "String".into(),
            lawpack.to_vec(),
            vec![("String", bytes(7))],
            refused,
        ),
        (
            "reserved Bytes",
            "Bytes".into(),
            lawpack.to_vec(),
            vec![("Bytes", bytes(7))],
            refused,
        ),
        (
            "reserved Record",
            "Record".into(),
            lawpack.to_vec(),
            vec![("Record", bytes(7))],
            refused,
        ),
        (
            "reserved Option",
            "Option".into(),
            lawpack.to_vec(),
            vec![("Option", bytes(7))],
            refused,
        ),
        (
            "reserved List",
            "List".into(),
            lawpack.to_vec(),
            vec![("List", bytes(7))],
            refused,
        ),
        (
            "reserved Map",
            "Map".into(),
            lawpack.to_vec(),
            vec![("Map", bytes(7))],
            refused,
        ),
        (
            "reserved CapabilityRef",
            "CapabilityRef".into(),
            lawpack.to_vec(),
            vec![("CapabilityRef", bytes(7))],
            refused,
        ),
        (
            "reserved ExternalActionRequest",
            "ExternalActionRequest".into(),
            lawpack.to_vec(),
            vec![("ExternalActionRequest", bytes(7))],
            refused,
        ),
        (
            "reserved Nominal",
            "Nominal".into(),
            lawpack.to_vec(),
            vec![("Nominal", bytes(7))],
            refused,
        ),
        (
            "reserved Variant",
            "Variant".into(),
            lawpack.to_vec(),
            vec![("Variant", bytes(7))],
            refused,
        ),
        (
            "reserved anonymous.record",
            "anonymous.record".into(),
            lawpack.to_vec(),
            vec![("anonymous.record", bytes(7))],
            refused,
        ),
        (
            "decoders differ: Bytes< without >, a Bytes record under that key",
            "Bytes<max=7".into(),
            lawpack.to_vec(),
            vec![("Bytes<max=7", bytes(7))],
            refused,
        ),
        (
            "decoders differ: Option<Bytes<max=7>>, a Bytes record under that key",
            "Option<Bytes<max=7>>".into(),
            lawpack.to_vec(),
            vec![("Option<Bytes<max=7>>", bytes(7))],
            refused,
        ),
        (
            // Echo's raw record is `{kind: "Int", width: "Bytes<max=7>"}`. The
            // compiler's typed `Int` holds only a width and serializes it as
            // the kind, so that raw record is not representable here; the
            // closest typed analogue is an `Int` whose width text is the
            // structural spelling. See TIR-TP-193 for the raw cases.
            "decoders differ: a named Int record (typed analogue)",
            "Local".into(),
            lawpack.to_vec(),
            vec![(
                "Local",
                CoreType::Int {
                    width: "Bytes<max=7>".to_owned(),
                },
            )],
            refused,
        ),
    ];
    let mismatches = rows
        .into_iter()
        .filter_map(|(name, read_type, imports, entries, expected)| {
            let mut intent = retained();
            read_type.clone_into(&mut intent.steps[0].binding.ty);
            let actual = typed_read_semantic_bound(&table(&imports, &entries), &intent);
            (actual != expected).then(|| format!("{name}: {actual:?}, expected {expected:?}"))
        })
        .collect::<Vec<_>>();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

#[test]
fn a_read_and_requirement_sharing_an_id_are_unsupported() {
    let mut intent = retained();
    STEP_ID.clone_into(&mut intent.requirements[0].id);
    intent.execution_order = Some(order(&[STEP_ID, STEP_ID]));
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::Order)
    );
}

#[test]
fn a_read_binding_named_as_the_input_is_unsupported() {
    let input_named = CoreExpr::Local {
        reference: local("arg.0", "$local0", READ_TYPE),
    };
    let mut intent = retained();
    "arg.0".clone_into(&mut intent.steps[0].binding.id);
    intent.requirements = vec![requirement(equality(
        input_named.clone(),
        input_field("expected"),
    ))];
    intent.result = input_named;
    assert_eq!(
        bound(&intent, RETAINED_M),
        unsupported(BoundDomainRule::Operands)
    );
}

/// The retained Core with a second import of `jedit.text@1` under another
/// alias, with `digest` (the first has `sha256:11…`).
fn retained_with_second_import(digest: &str) -> CoreModule {
    let mut core = table(&["jedit.text@1"], &[(READ_TYPE, bytes(RETAINED_M))]);
    let mut second = core.imports[0].clone();
    second.alias = Some("again".to_owned());
    second.resource.digest = Some(digest.to_owned());
    core.imports.push(second);
    core
}

/// Ruling V2 refuses a type that more than one coordinate could qualify. Two
/// imports of one lawpack coordinate (one digest, two aliases) are one
/// qualifier, so the retained key is priced.
#[test]
fn two_aliases_of_one_import_are_one_qualifier() {
    let core = retained_with_second_import(&format!("sha256:{}", "1".repeat(64)));
    assert_eq!(typed_read_semantic_bound(&core, &retained()), Ok(1_048_584));
}

/// Two imports with one coordinate but different digests are not "the same
/// import"; which definition the type names is undecided, so it is refused.
#[test]
fn one_import_coordinate_with_two_digests_is_refused() {
    let core = retained_with_second_import(&format!("sha256:{}", "2".repeat(64)));
    assert_eq!(
        typed_read_semantic_bound(&core, &retained()),
        unsupported(BoundDomainRule::OneRead)
    );
}

/// Two aliases of one lawpack whose digests differ only in hexadecimal case
/// name the same canonical digest bytes, so they are one qualifier.
#[test]
fn aliases_whose_digests_differ_only_in_hex_case_are_one_qualifier() {
    let mut core = retained_with_second_import(&format!("sha256:{}", "A".repeat(64)));
    core.imports[0].resource.digest = Some(format!("sha256:{}", "a".repeat(64)));
    assert_eq!(typed_read_semantic_bound(&core, &retained()), Ok(1_048_584));
}

/// One prefix-shape row: name, consuming coordinate, import, read type text and
/// the expected result.
type PrefixRow = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    Result<u64, SemanticBoundError>,
);

/// The consuming coordinate `C` and an imported coordinate `D` where one is a
/// textual prefix of the other. Any text that begins with `C.` is refused
/// first, empty suffix included, as Echo's decoders strip `C.` before lookup;
/// only then is an imported qualifier, with a nonempty name, considered.
#[test]
fn the_consuming_prefix_is_refused_before_imported_qualifiers() {
    let rows: [PrefixRow; 7] = [
        (
            "C = a@1.b, D = a@1, X = D.T (not under C)",
            "a@1.b",
            "a@1",
            "a@1.T",
            Ok(priced(7)),
        ),
        (
            "C = a@1.2, D = a@1, X = C. (empty suffix)",
            "a@1.2",
            "a@1",
            "a@1.2.",
            unsupported(BoundDomainRule::OneRead),
        ),
        (
            "C = a@1.2, D = a@1, X = C.T",
            "a@1.2",
            "a@1",
            "a@1.2.T",
            unsupported(BoundDomainRule::OneRead),
        ),
        (
            "C = a@1, D = a@1.2, X = D.T",
            "a@1",
            "a@1.2",
            "a@1.2.T",
            unsupported(BoundDomainRule::OneRead),
        ),
        (
            "C = a@1, D = a@1.b, X = D.T",
            "a@1",
            "a@1.b",
            "a@1.b.T",
            unsupported(BoundDomainRule::OneRead),
        ),
        (
            "C = a@1.b, D = a@1, X = C.T",
            "a@1.b",
            "a@1",
            "a@1.b.T",
            unsupported(BoundDomainRule::OneRead),
        ),
        (
            "C = a@1.2, D = a@1, X = D.T (not under C)",
            "a@1.2",
            "a@1",
            "a@1.T",
            Ok(priced(7)),
        ),
    ];
    let mismatches = rows
        .into_iter()
        .filter_map(|(name, consumer, import, read_type, expected)| {
            let mut core = table(&[import], &[(read_type, bytes(7))]);
            consumer.clone_into(&mut core.coordinate);
            let mut intent = retained();
            read_type.clone_into(&mut intent.steps[0].binding.ty);
            let actual = typed_read_semantic_bound(&core, &intent);
            (actual != expected).then(|| format!("{name}: {actual:?}, expected {expected:?}"))
        })
        .collect::<Vec<_>>();
    assert!(mismatches.is_empty(), "{mismatches:#?}");
}

// ---------------------------------------------------------------------------
// N typed reads (W9 beyond one read). Oracle: `ambyte-tariff/2`, summed by
// hand as `U = sum(5 + M_i) + N * (2 + 1)`: every read is followed by its own
// comparison and guard.
// ---------------------------------------------------------------------------

/// The retained intent widened to `count` reads. Read `i` has binding
/// `local.i`, reads `input.atom<i>` and is compared with `input.expected<i>`.
/// The order is read 0, requirement 0, read 1, requirement 1, and so on; the
/// result is the last read.
fn reads(count: usize) -> TargetIrIntent {
    let mut intent = retained();
    intent.steps.clear();
    intent.requirements.clear();
    let mut ids: Vec<String> = Vec::new();
    for at in 0..count {
        let mut step = read_step(&format!("replaceRange.step.{at}"));
        step.binding = local(&format!("local.{at}"), &format!("$local{at}"), READ_TYPE);
        step.input = input_field(&format!("atom{at}"));
        let mut requirement = requirement(equality(
            CoreExpr::Local {
                reference: step.binding.clone(),
            },
            input_field(&format!("expected{at}")),
        ));
        requirement.id = format!("replaceRange.require.{at}");
        ids.push(step.id.clone());
        ids.push(requirement.id.clone());
        intent.steps.push(step);
        intent.requirements.push(requirement);
    }
    intent.execution_order = Some(
        ids.iter()
            .map(|id| TargetIrOrderEntry::Instruction(id.clone()))
            .collect(),
    );
    intent.result = CoreExpr::Local {
        reference: intent.steps[count - 1].binding.clone(),
    };
    intent
}

#[test]
fn one_read_through_the_sequence_is_the_retained_bound() {
    assert_eq!(bound(&reads(1), RETAINED_M), Ok(1_048_584));
}

#[test]
fn two_reads_sum_each_reads_worst_case_and_both_fixed_charges() {
    // Two reads, M = 1,048,576 on both: 2 * (5 + 1,048,576) + 2 * (2 + 1).
    let expected = 2 * (READ_LOOKUP + READ_PER_BYTE * RETAINED_M) + 2 * (CMP + REQUIRE);
    assert_eq!(expected, 2_097_168);
    assert_eq!(bound(&reads(2), RETAINED_M), Ok(expected));
}

#[test]
fn three_reads_follow_the_same_formula() {
    // 3 * (5 + 8) + 3 * 3 = 39 + 9 = 48.
    assert_eq!(bound(&reads(3), 8), Ok(48));
}

#[test]
fn the_sum_overflows_at_the_event_that_leaves_u64() {
    // One read of M = 2^64 - 9 gives exactly 2^64 - 1 (Table 53); a second
    // read cannot fit, and its read event is where the sum leaves `u64`.
    assert_eq!(bound(&reads(1), u64::MAX - 8), Ok(u64::MAX));
    assert_eq!(
        bound(&reads(2), u64::MAX - 8),
        Err(SemanticBoundError::Overflow {
            event: ChargedEvent::TypedAtomRead
        })
    );
}

#[test]
fn a_read_without_its_own_requirement_is_outside_the_domain() {
    let mut intent = reads(2);
    intent.requirements.pop();
    intent.execution_order = Some(order(&[
        "replaceRange.step.0",
        "replaceRange.require.0",
        "replaceRange.step.1",
    ]));
    assert_eq!(
        bound(&intent, 8),
        unsupported(BoundDomainRule::OneEqualityRequirement)
    );
}

#[test]
fn two_reads_of_one_declared_atom_are_outside_the_domain() {
    let mut intent = reads(2);
    intent.steps[1].input = input_field("atom0");
    assert_eq!(bound(&intent, 8), unsupported(BoundDomainRule::OneRead));
}

#[test]
fn a_read_after_both_requirements_is_not_straight_line_pairs() {
    let mut intent = reads(2);
    intent.execution_order = Some(order(&[
        "replaceRange.step.0",
        "replaceRange.step.1",
        "replaceRange.require.0",
        "replaceRange.require.1",
    ]));
    assert_eq!(bound(&intent, 8), unsupported(BoundDomainRule::Order));
}

#[test]
fn a_requirement_that_compares_another_read_is_outside_the_domain() {
    let mut intent = reads(2);
    intent.requirements[1] = {
        let mut requirement = requirement(equality(
            CoreExpr::Local {
                reference: intent.steps[0].binding.clone(),
            },
            input_field("expected1"),
        ));
        requirement.id = "replaceRange.require.1".to_owned();
        requirement
    };
    assert_eq!(bound(&intent, 8), unsupported(BoundDomainRule::Operands));
}

#[test]
fn a_second_read_that_is_not_a_typed_read_is_outside_the_domain() {
    let mut intent = reads(2);
    "echo.dpo@1.other".clone_into(&mut intent.steps[1].target_intrinsic);
    assert_eq!(bound(&intent, 8), unsupported(BoundDomainRule::OneRead));
}

#[test]
fn a_result_that_is_no_read_is_outside_the_domain() {
    let mut intent = reads(2);
    intent.result = input_field("expected0");
    assert_eq!(
        bound(&intent, 8),
        unsupported(BoundDomainRule::ResultAndBasis)
    );
}

#[test]
fn a_read_compared_with_itself_is_outside_the_domain() {
    for count in [1, 2] {
        let mut intent = reads(count);
        let own = CoreExpr::Local {
            reference: intent.steps[0].binding.clone(),
        };
        intent.requirements[0] = requirement(equality(own.clone(), own));
        assert_eq!(
            bound(&intent, 8),
            unsupported(BoundDomainRule::Operands),
            "{count} reads"
        );
    }
}

#[test]
fn the_table_storage_order_does_not_change_membership() {
    let expected = bound(&reads(2), RETAINED_M);
    assert_eq!(expected, Ok(2_097_168));
    let mut steps_swapped = reads(2);
    steps_swapped.steps.swap(0, 1);
    assert_eq!(bound(&steps_swapped, RETAINED_M), expected);
    let mut requirements_swapped = reads(2);
    requirements_swapped.requirements.swap(0, 1);
    assert_eq!(bound(&requirements_swapped, RETAINED_M), expected);
}

#[test]
fn each_read_contributes_its_own_maximum() {
    // Two reads of different declared maxima: (5 + 10) + (5 + 1,000) + 2 * 3.
    const SECOND_TYPE: &str = "jedit.text@1.OtherBytes";
    let mut core = types(10);
    core.types.insert(SECOND_TYPE.to_owned(), bytes(1_000));
    let mut intent = reads(2);
    SECOND_TYPE.clone_into(&mut intent.steps[1].binding.ty);
    intent.result = CoreExpr::Local {
        reference: intent.steps[1].binding.clone(),
    };
    assert_eq!(
        typed_read_semantic_bound(&core, &intent),
        Ok(15 + 1_005 + 6)
    );
}

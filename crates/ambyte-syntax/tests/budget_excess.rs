//! A shared-read budget refusal carries its required and declared amounts as
//! typed data (#556).
//!
//! Oracle: Hello Echo's shared-read minimum, pinned as [`MINIMUM`] and shown
//! to be the minimum by the budgets around it. A refusal for unestablished
//! work has the same stage and kind, so only the typed detail tells them apart.
use ambyte_syntax::{
    compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle, parse_module,
    prepare_lawpack_compilation, BudgetExcess, CompilerError, CompilerErrorKind, CompilerStage,
    CoreBudget, CoreCostSchedule, CoreModule,
};

const MANIFEST: &[u8] = include_bytes!("../../../fixtures/lawpack/hello-echo/manifest.cbor");
const EXPORTS: &[u8] = include_bytes!("../../../fixtures/lawpack/hello-echo/exports.cbor");
const ADAPTER: &[u8] = include_bytes!("../../../fixtures/lawpack/hello-echo/adapter.cbor");
const SOURCE: &str = include_str!("../../../fixtures/lawpack/hello-echo/create-greeting.ambyte");
const CEILING: u64 = u64::MAX / 4;
/// Hello Echo's shared-read minimum (steps, allocated bytes) without an
/// effect cost template.
const MINIMUM: (u64, u64) = (50, 6339);

fn compile(
    source: &str,
    schedule: CoreCostSchedule,
    (steps, bytes): (u64, u64),
) -> Result<CoreModule, Vec<CompilerError>> {
    let budget = CoreBudget {
        max_steps: steps,
        max_allocated_bytes: bytes,
        max_output_bytes: CEILING,
    };
    compile_declaring(source, schedule, budget)
}

fn compile_declaring(
    source: &str,
    schedule: CoreCostSchedule,
    budget: CoreBudget,
) -> Result<CoreModule, Vec<CompilerError>> {
    let bundle = decode_lawpack_bundle(MANIFEST, EXPORTS).expect("Hello Echo lawpack");
    let adapter = decode_lawpack_adapter(&bundle, "echo.dpo@1", ADAPTER).expect("adapter");
    let fixture = parse_module(SOURCE).expect("fixture");
    let preparation = prepare_lawpack_compilation(&fixture, &bundle, &adapter).expect("facts");
    compile_to_core(
        &parse_module(source).expect("source"),
        &preparation
            .compiler_context()
            .clone()
            .with_core_cost_schedule(schedule)
            .with_budget("hello.smallCreateBudget", budget),
    )
}

/// The typed detail of the one refusal, whose stage and kind are the same for
/// every cause tested here.
fn refusal(source: &str, schedule: CoreCostSchedule, declared: (u64, u64)) -> Option<BudgetExcess> {
    detail(compile(source, schedule, declared))
}

fn detail(result: Result<CoreModule, Vec<CompilerError>>) -> Option<BudgetExcess> {
    let errors = result.expect_err("refused");
    let [error] = errors.as_slice() else {
        panic!("one refusal: {errors:#?}");
    };
    assert_eq!(
        (error.stage, error.kind),
        (CompilerStage::TypeCheck, CompilerErrorKind::InvalidBound),
        "{error:#?}"
    );
    error.budget_excess
}

#[test]
fn a_shared_read_budget_refusal_carries_the_required_and_declared_amounts() {
    let shared = CoreCostSchedule::SharedReads;
    assert!(compile(SOURCE, shared, MINIMUM).is_ok(), "exact minimum");
    for declared in [
        (MINIMUM.0 - 1, MINIMUM.1),
        (MINIMUM.0, MINIMUM.1 - 1),
        (MINIMUM.0 - 1, MINIMUM.1 - 1),
    ] {
        assert_eq!(
            refusal(SOURCE, shared, declared),
            Some(BudgetExcess {
                required_steps: MINIMUM.0,
                declared_steps: declared.0,
                required_allocated_bytes: MINIMUM.1,
                declared_allocated_bytes: declared.1,
            })
        );
    }
}

#[test]
fn a_refusal_for_unestablished_work_has_no_budget_detail() {
    // The provider value shape cannot express text, so this `let` leaves the
    // effect program's shared-read work unestablished at any budget.
    let unestablished = SOURCE.replace(
        "  let receipt",
        "  let note: String<max=256> = input.message;\n  let receipt",
    );
    assert_ne!(unestablished, SOURCE);
    for declared in [(CEILING, CEILING), (0, 0)] {
        assert_eq!(
            refusal(&unestablished, CoreCostSchedule::SharedReads, declared),
            None
        );
    }
}

#[test]
fn a_copying_budget_refusal_has_no_budget_detail() {
    // No copying check knows the whole required work, so none reports it.
    // The helper call gives the copying source checker work to charge.
    let source = SOURCE
        .replace(
            "intent createGreeting",
            "fn same(value: U64) -> U64 {\n  return value;\n}\n\nintent createGreeting",
        )
        .replace("  let receipt", "  let one: U64 = same(1);\n  let receipt");
    let copying = CoreCostSchedule::Copying;
    assert!(compile(&source, copying, (CEILING, CEILING)).is_ok());
    assert_eq!(refusal(&source, copying, (0, 0)), None);
}

#[test]
fn a_shared_read_refusal_of_loop_steps_has_no_budget_detail() {
    // The source checker refuses a step budget below the loop's three
    // iterations before the shared meter runs, so the whole work is unknown.
    let source = SOURCE.replace(
        "  let receipt",
        "  let items: List<U64, max=3> = [1u64, 2u64, 3u64];\n  for i in items bounded 3 {\n    require i <= 9u64 else hello.AlreadyExists;\n  }\n  let receipt",
    );
    let shared = CoreCostSchedule::SharedReads;
    assert!(compile(&source, shared, (CEILING, CEILING)).is_ok());
    assert_eq!(refusal(&source, shared, (2, CEILING)), None);
    // At the loop's own step count the meter refuses, with the detail.
    let metered = refusal(&source, shared, (3, CEILING)).expect("metered refusal");
    assert_eq!(metered.declared_steps, 3);
    assert!(metered.required_steps > 3, "{metered:?}");
}

#[test]
fn a_shared_read_refusal_of_output_bytes_has_no_budget_detail() {
    let declaring = |max_output_bytes| {
        compile_declaring(
            SOURCE,
            CoreCostSchedule::SharedReads,
            CoreBudget {
                max_steps: MINIMUM.0,
                max_allocated_bytes: MINIMUM.1,
                max_output_bytes,
            },
        )
    };
    assert!(declaring(CEILING).is_ok());
    assert_eq!(detail(declaring(0)), None);
}

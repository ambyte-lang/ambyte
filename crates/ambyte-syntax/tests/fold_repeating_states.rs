//! Compiling a fold whose abstract state repeats does not depend on its bound
//! (#535). The step swaps two lists of different proven lengths and builds a
//! list from the first, so consecutive rounds cost different amounts and the
//! length bounds have period two. Before the fix the compiler evaluated all
//! 10^12 rounds, so this suite did not finish.
use ambyte_syntax::{
    compile_to_core, lower_to_target_ir, parse_module, CompilerContext, CompilerErrorKind,
    CoreBudget, CoreCostSchedule, CoreModule, ResourceRef, TargetIrLoweringFacts,
    TargetLoweringStatus,
};

const CEILING: u64 = u64::MAX / 4;

fn budget(steps: u64, bytes: u64) -> CoreBudget {
    CoreBudget {
        max_steps: steps,
        max_allocated_bytes: bytes,
        max_output_bytes: CEILING,
    }
}

fn swapping(rounds: u64) -> String {
    format!(
        "package cost.swap@1;
type State = {{ a: List<U64, max=8>, b: List<U64, max=8> }};
fn step(s: State) -> State {{
  let doubled = listConcat(s.a, s.a);
  return {{ a: s.b, b: s.a }};
}}
type In = {{ n: U64 }};
type Out = {{ n: U64 }};
intent run(input: In) returns Out profile p.read basis none budget <= p.b {{
  let initial: State = {{ a: [1u64], b: [1u64, 2u64, 3u64] }};
  let final = fold(initial, step, {rounds}u64);
  return {{ n: listLen(final.a) }};
}}"
    )
}

fn compile(rounds: u64, budget: CoreBudget) -> Result<CoreModule, Vec<CompilerErrorKind>> {
    compile_to_core(
        &parse_module(&swapping(rounds)).expect("fixture parses"),
        &CompilerContext::new()
            .with_core_cost_schedule(CoreCostSchedule::SharedReads)
            .with_operation_profile("p.read", "continuum.profile.read-only/v1")
            .with_budget("p.b", budget),
    )
    .map_err(|errors| errors.into_iter().map(|error| error.kind).collect())
}

fn minimum(accepts: impl Fn(u64) -> bool) -> u64 {
    assert!(accepts(CEILING), "generous-budget control");
    let (mut low, mut high) = (0, CEILING);
    while low < high {
        let middle = low + (high - low) / 2;
        if accepts(middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    high
}

/// Minimum accepted (steps, bytes) at source admission.
fn minimums(rounds: u64) -> (u64, u64) {
    (
        minimum(|steps| compile(rounds, budget(steps, CEILING)).is_ok()),
        minimum(|bytes| compile(rounds, budget(CEILING, bytes)).is_ok()),
    )
}

fn lowers(core: &CoreModule) -> bool {
    let facts = TargetIrLoweringFacts {
        target_profile: ResourceRef {
            coordinate: "echo.dpo@1".into(),
            digest: Some(format!("sha256:{}", "1".repeat(64))),
        },
        target_ir_domain: "echo.span-ir/v3".into(),
        operation_profiles: vec!["continuum.profile.read-only/v1".into()],
        obstruction_coordinates: Vec::new(),
        effect_lowerings: Vec::new(),
        effect_signatures: Vec::new(),
        pure_functions: Vec::new(),
    };
    lower_to_target_ir(core, &facts).status == TargetLoweringStatus::Lowered
}

#[test]
fn a_swapping_fold_with_a_large_bound_has_its_exact_minimum_budget() {
    let small = [minimums(0), minimums(1), minimums(2), minimums(3)];
    let first = (small[1].0 - small[0].0, small[1].1 - small[0].1);
    let second = (small[2].0 - small[1].0, small[2].1 - small[1].1);
    assert_ne!(first, second, "consecutive rounds cost different amounts");
    assert_eq!(
        small[3],
        (small[2].0 + first.0, small[2].1 + first.1),
        "the third round costs what the first did"
    );
    let pairs = 500_000_000_000;
    let even = (
        small[0].0 + pairs * (first.0 + second.0),
        small[0].1 + pairs * (first.1 + second.1),
    );
    assert_eq!(minimums(2 * pairs), even);
    assert_eq!(
        minimums(2 * pairs + 1),
        (even.0 + first.0, even.1 + first.1)
    );

    let mut core = compile(2 * pairs, budget(even.0, even.1)).expect("source minimum compiles");
    assert!(lowers(&core));
    for below in [budget(even.0 - 1, even.1), budget(even.0, even.1 - 1)] {
        for intent in core.intents.values_mut() {
            intent.core_evaluation_budget = below.clone();
        }
        assert!(!lowers(&core), "native Target refuses one unit below");
    }
}

#[test]
fn a_swapping_fold_whose_charge_overflows_is_refused() {
    assert_eq!(
        compile(u64::MAX, budget(u64::MAX, u64::MAX)).unwrap_err(),
        [CompilerErrorKind::InvalidBound]
    );
}

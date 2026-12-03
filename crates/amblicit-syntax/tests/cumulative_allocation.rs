//! `maxAllocatedBytes` is cumulative logical allocation (#328).
//!
//! Oracle: every value an evaluation builds counts, whether or not it is still
//! live when the next one is built. A program that builds `n` temporaries one
//! after another, each dead as soon as its length is read, therefore needs at
//! least `n` times one temporary's size, under both cost schedules. A peak-live
//! meter would charge a single temporary and make the minimum independent of
//! `n`.
use amblicit_syntax::{
    compile_to_core, parse_module, CompilerContext, CompilerErrorKind, CoreBudget, CoreCostSchedule,
};

use std::fmt::Write as _;

const CEILING: u64 = u64::MAX / 4;
/// One concatenation of two 256-byte values: one cell (64 bytes) plus the
/// 512-byte payload.
const ONE_TEMPORARY: u64 = 64 + 512;

fn budget(steps: u64, bytes: u64) -> CoreBudget {
    CoreBudget {
        max_steps: steps,
        max_allocated_bytes: bytes,
        max_output_bytes: CEILING,
    }
}

/// `count` sequential calls; each builds one temporary that is dead once its
/// length is read. The helper makes the copying-schedule source checker meter
/// the intent.
fn source(count: u64, temporary: bool) -> String {
    let mut lets = String::new();
    for i in 0..count {
        writeln!(lets, "  let n{i} = measure(input.a);").expect("string write");
    }
    let body = if temporary {
        "let t = a + a;\n  return len(t);"
    } else {
        "let t = a;\n  return len(t);"
    };
    format!(
        "package cost.cumulative@1;
fn measure(a: Bytes<max=256>) -> U64 {{
  {body}
}}
type In = {{ a: Bytes<max=256> }};
type Out = {{ n: U64 }};
intent run(input: In) returns Out profile p.read basis none budget <= p.b {{
{lets}  return {{ n: n0 }};
}}"
    )
}

/// Whether the budget is admitted. A refusal must be the structured
/// `InvalidBound` kind, so an unrelated failure cannot pass for one.
fn compiles(schedule: CoreCostSchedule, count: u64, temporary: bool, bytes: u64) -> bool {
    match compile_to_core(
        &parse_module(&source(count, temporary)).expect("fixture parses"),
        &CompilerContext::new()
            .with_core_cost_schedule(schedule)
            .with_operation_profile("p.read", "continuum.profile.read-only/v1")
            .with_budget("p.b", budget(CEILING, bytes)),
    ) {
        Ok(_) => true,
        Err(errors) => {
            assert!(
                errors
                    .iter()
                    .all(|error| error.kind == CompilerErrorKind::InvalidBound),
                "{errors:#?}"
            );
            false
        }
    }
}

/// Least `maxAllocatedBytes` the source checker admits.
fn minimum_bytes(schedule: CoreCostSchedule, count: u64, temporary: bool) -> u64 {
    assert!(
        compiles(schedule, count, temporary, CEILING),
        "generous-budget control"
    );
    let (mut low, mut high) = (0, CEILING);
    while low < high {
        let middle = low + (high - low) / 2;
        if compiles(schedule, count, temporary, middle) {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    high
}

/// `copying_reads` is what the copying schedule additionally charges per call
/// for the operand read (320 bytes) and the read of the temporary (256 bytes)
/// that the control does not make; the shared-read schedule charges reads
/// nothing. Requiring them on top of the temporary's own size means a meter
/// that dropped the temporary's charge cannot pass on read charges alone.
fn each_extra_dead_temporary_adds_its_size(schedule: CoreCostSchedule, copying_reads: u64) {
    let (few, many) = (2, 10);
    // The same calls binding `a` instead of `a + a` make one fewer operand
    // read and build no concatenation result.
    let growth = |temporary| {
        minimum_bytes(schedule, many, temporary) - minimum_bytes(schedule, few, temporary)
    };
    let (with, without) = (growth(true), growth(false));
    assert!(
        with >= without + (many - few) * (ONE_TEMPORARY + copying_reads),
        "{schedule:?}: {} extra dead temporaries added {with} bytes, against {without} without them",
        many - few
    );
}

#[test]
fn dead_temporaries_are_charged_cumulatively_under_the_copying_schedule() {
    each_extra_dead_temporary_adds_its_size(CoreCostSchedule::Copying, 320 + 256);
}

#[test]
fn dead_temporaries_are_charged_cumulatively_under_the_shared_read_schedule() {
    each_extra_dead_temporary_adds_its_size(CoreCostSchedule::SharedReads, 0);
}

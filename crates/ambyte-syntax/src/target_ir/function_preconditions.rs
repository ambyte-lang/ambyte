//! Target-owned judgment of source-function preconditions over untrusted Core.
//! The compiler's proof is not consulted: Target re-proves each call site from
//! the facts that dominate it, and seeds each body with its own preconditions.
use super::{unsigned_subtraction::proven_order, CoreExpr, CoreModule, CorePredicate};
use crate::core_ir::{instantiate_precondition, CompareOp, CoreFunction, LocalRef};

/// The source function a callee names, when it names one.
pub(super) fn source_function<'a>(
    module: &'a CoreModule,
    callee: &str,
) -> Option<&'a CoreFunction> {
    callee
        .strip_prefix(module.coordinate.as_str())?
        .strip_prefix('.')
        .and_then(|name| module.functions.get(name))
}

/// Whether every precondition of a source-function call, instantiated with
/// its arguments, follows from the dominating facts. Non-source calls and
/// precondition-free functions impose nothing.
pub(super) fn call_is_established(
    module: &CoreModule,
    callee: &str,
    args: &[CoreExpr],
    facts: &[&CorePredicate],
) -> bool {
    let Some(function) = source_function(module, callee) else {
        return true;
    };
    args.len() == function.params.len()
        && function.preconditions.iter().all(|precondition| {
            let obligation = instantiate_precondition(precondition, &function.params, args);
            discharged(&obligation, facts)
        })
}

/// A precondition names parameters and pure operations only: no source call,
/// fold or match, so call-site instantiation never re-binds or evaluates.
pub(super) fn has_admissible_shape(module: &CoreModule, predicate: &CorePredicate) -> bool {
    match predicate {
        CorePredicate::True | CorePredicate::False => true,
        CorePredicate::Not(inner) => has_admissible_shape(module, inner),
        CorePredicate::All(items) | CorePredicate::Any(items) => {
            items.iter().all(|item| has_admissible_shape(module, item))
        }
        CorePredicate::Compare { left, right, .. } => {
            expression_is_admissible(module, left) && expression_is_admissible(module, right)
        }
    }
}

fn expression_is_admissible(module: &CoreModule, expression: &CoreExpr) -> bool {
    match expression {
        CoreExpr::Fold { .. }
        | CoreExpr::Match { .. }
        | CoreExpr::Fail { .. }
        | CoreExpr::OrderedRecord { .. } => false,
        CoreExpr::Local { .. } | CoreExpr::Const(_) => true,
        CoreExpr::Variant { payload, .. } => payload
            .as_deref()
            .is_none_or(|payload| expression_is_admissible(module, payload)),
        CoreExpr::Field { base, .. } => expression_is_admissible(module, base),
        CoreExpr::Record { fields } => fields
            .values()
            .all(|value| expression_is_admissible(module, value)),
        CoreExpr::List { values } => values
            .iter()
            .all(|value| expression_is_admissible(module, value)),
        CoreExpr::Call { callee, args, .. } => {
            source_function(module, callee).is_none()
                && args
                    .iter()
                    .all(|value| expression_is_admissible(module, value))
        }
        CoreExpr::If {
            predicate,
            then_value,
            else_value,
        } => {
            has_admissible_shape(module, predicate)
                && expression_is_admissible(module, then_value)
                && expression_is_admissible(module, else_value)
        }
    }
}

/// Whether every local a precondition reads, including inside conditional
/// predicates, is exactly one of the parameters. A precondition naming any
/// other local would let a call site's unrelated local satisfy it.
pub(super) fn names_only(predicate: &CorePredicate, params: &[LocalRef]) -> bool {
    match predicate {
        CorePredicate::True | CorePredicate::False => true,
        CorePredicate::Not(inner) => names_only(inner, params),
        CorePredicate::All(items) | CorePredicate::Any(items) => {
            items.iter().all(|item| names_only(item, params))
        }
        CorePredicate::Compare { left, right, .. } => {
            expression_names_only(left, params) && expression_names_only(right, params)
        }
    }
}

fn expression_names_only(expression: &CoreExpr, params: &[LocalRef]) -> bool {
    match expression {
        CoreExpr::Local { reference } => params.contains(reference),
        CoreExpr::Const(_) => true,
        CoreExpr::Fold { .. }
        | CoreExpr::Match { .. }
        | CoreExpr::Fail { .. }
        | CoreExpr::OrderedRecord { .. } => false,
        CoreExpr::Variant { payload, .. } => payload
            .as_deref()
            .is_none_or(|payload| expression_names_only(payload, params)),
        CoreExpr::Field { base, .. } => expression_names_only(base, params),
        CoreExpr::Record { fields } => fields
            .values()
            .all(|value| expression_names_only(value, params)),
        CoreExpr::List { values } | CoreExpr::Call { args: values, .. } => values
            .iter()
            .all(|value| expression_names_only(value, params)),
        CoreExpr::If {
            predicate,
            then_value,
            else_value,
        } => {
            names_only(predicate, params)
                && expression_names_only(then_value, params)
                && expression_names_only(else_value, params)
        }
    }
}

fn discharged(obligation: &CorePredicate, facts: &[&CorePredicate]) -> bool {
    match obligation {
        CorePredicate::True => true,
        CorePredicate::All(items) => items.iter().all(|item| discharged(item, facts)),
        CorePredicate::Compare {
            op: CompareOp::Le,
            left,
            right,
        } => proven_order(right, left, facts),
        CorePredicate::Compare {
            op: CompareOp::Ge,
            left,
            right,
        } => proven_order(left, right, facts),
        _ => facts.iter().any(|fact| contains(fact, obligation)),
    }
}

fn contains(fact: &CorePredicate, wanted: &CorePredicate) -> bool {
    match fact {
        CorePredicate::All(items) if fact != wanted => {
            items.iter().any(|item| contains(item, wanted))
        }
        _ => fact == wanted || mirrors(fact, wanted),
    }
}

/// Whether `wanted` is `fact` with its operands swapped and its operator
/// mirrored (`a < b` and `b > a`; `a == b` and `b == a`). Borrows only.
fn mirrors(fact: &CorePredicate, wanted: &CorePredicate) -> bool {
    let (
        CorePredicate::Compare { op, left, right },
        CorePredicate::Compare {
            op: wanted_op,
            left: wanted_left,
            right: wanted_right,
        },
    ) = (fact, wanted)
    else {
        return false;
    };
    let mirrored = match op {
        CompareOp::Lt => CompareOp::Gt,
        CompareOp::Gt => CompareOp::Lt,
        CompareOp::Le => CompareOp::Ge,
        CompareOp::Ge => CompareOp::Le,
        CompareOp::Eq => CompareOp::Eq,
        CompareOp::Ne => CompareOp::Ne,
    };
    *wanted_op == mirrored && wanted_left == right && wanted_right == left
}

#[cfg(test)]
mod tests {
    use super::super::{
        validate_source_function_bodies, TargetLoweringFailure, TargetLoweringFailureKind,
    };
    use super::{names_only, CoreExpr, CoreModule, CorePredicate, LocalRef};
    use crate::core_ir::{
        validate_core_module_type_integrity, CompareOp, CoreTypeIntegrityFailure,
        CoreTypeIntegrityFailureKind, CoreValue,
    };
    use crate::{compile_to_core, parse_module, CompilerContext, CoreBudget};

    fn local(id: &str, alpha: &str) -> LocalRef {
        LocalRef {
            id: id.into(),
            alpha_name: alpha.into(),
            ty: "U64".into(),
        }
    }

    fn compare(left: CoreExpr, right: CoreExpr) -> CorePredicate {
        CorePredicate::Compare {
            op: CompareOp::Le,
            left,
            right,
        }
    }

    /// Target's own scope rule, independent of Core integrity (which refuses
    /// the same inputs first inside `lower_to_target_ir`).
    #[test]
    fn names_only_admits_exactly_the_parameters() {
        let params = [local("arg.0", "$arg0"), local("arg.1", "$arg1")];
        let param = |index: usize| CoreExpr::Local {
            reference: params[index].clone(),
        };
        let stranger = CoreExpr::Local {
            reference: local("local.0", "$local0"),
        };
        let renamed = CoreExpr::Local {
            reference: local("arg.0", "$other"),
        };
        assert!(names_only(&compare(param(0), param(1)), &params));
        assert!(!names_only(&compare(stranger.clone(), param(1)), &params));
        assert!(!names_only(&compare(renamed, param(1)), &params));
        // A local hidden in a conditional's own predicate is still found.
        let hidden = CoreExpr::If {
            predicate: Box::new(compare(stranger, param(0))),
            then_value: Box::new(CoreExpr::Const(CoreValue::Bool(true))),
            else_value: Box::new(CoreExpr::Const(CoreValue::Bool(false))),
        };
        assert!(!names_only(&compare(hidden, param(1)), &params));
    }

    /// Core whose function `first` carries exactly `precondition`. Its one
    /// parameter is the `U64` local `arg.0`, and nothing calls it, so only the
    /// precondition itself is judged.
    fn module_with(precondition: CorePredicate) -> CoreModule {
        let source = "package preconditions.example@1;
          fn first(start: U64) -> U64 where start == start { return start; }
          type Input = { start: U64 }; type Output = { value: U64 };
          intent evaluate(input: Input) returns Output profile p.read basis none budget <= p.small {
            let value = input.start; return { value };
          }";
        let budget = CoreBudget {
            max_steps: 4096,
            max_allocated_bytes: 1 << 20,
            max_output_bytes: 1 << 20,
        };
        let context = CompilerContext::new()
            .with_operation_profile("p.read", "continuum.profile.read-only/v1")
            .with_budget("p.small", budget);
        let mut core = compile_to_core(&parse_module(source).unwrap(), &context).unwrap();
        core.functions.get_mut("first").unwrap().preconditions = vec![precondition];
        core
    }

    /// Both validators on the same Core. Target's judgment is called directly,
    /// so a refusal by Core cannot stand in for one by Target.
    fn judge(
        precondition: CorePredicate,
    ) -> (
        Result<(), CoreTypeIntegrityFailure>,
        Option<TargetLoweringFailure>,
    ) {
        let core = module_with(precondition);
        (
            validate_core_module_type_integrity(&core).map(|_| ()),
            validate_source_function_bodies(&core, &[], &[]),
        )
    }

    /// `operand == operand`, a well-typed comparison for every operand below.
    fn itself(operand: &CoreExpr) -> CorePredicate {
        CorePredicate::Compare {
            op: CompareOp::Eq,
            left: operand.clone(),
            right: operand.clone(),
        }
    }

    fn start() -> CoreExpr {
        CoreExpr::Local {
            reference: local("arg.0", "$arg0"),
        }
    }

    fn record(value: CoreExpr) -> CoreExpr {
        CoreExpr::Record {
            fields: [("value".to_owned(), value)].into(),
        }
    }

    fn ordered_record(value: CoreExpr) -> CoreExpr {
        CoreExpr::OrderedRecord {
            fields: vec![("value".to_owned(), value)],
        }
    }

    fn field_of(base: CoreExpr) -> CoreExpr {
        CoreExpr::Field {
            base: Box::new(base),
            field: "value".into(),
        }
    }

    fn assert_target_refuses(name: &str, target: Option<&TargetLoweringFailure>) {
        assert_eq!(
            target.map(|failure| (failure.kind, failure.detail.as_str())),
            Some((
                TargetLoweringFailureKind::InvalidCoreIdentity,
                "source function preconditions.example@1.first: \
                 a precondition is not a total, typed predicate over the parameters",
            )),
            "{name}"
        );
    }

    /// Oracle: the language specification. "Function Preconditions" admits
    /// constructors and field access over parameters. "Typed Function
    /// Failures" gives an ordinary `record` to fields that cannot fail, and
    /// allows `fail` only in a function body.
    #[test]
    fn core_and_target_agree_on_scalar_record_and_failing_preconditions() {
        for (name, operand) in [
            ("scalar", start()),
            ("record", record(start())),
            ("field of a record", field_of(record(start()))),
        ] {
            assert_eq!(judge(itself(&operand)), (Ok(()), None), "{name}");
        }

        let failing = ordered_record(CoreExpr::Fail {
            failure: "preconditions.example@1.Stop".into(),
        });
        let (core, target) = judge(itself(&failing));
        let failure = core.expect_err("Core refuses `fail` in a precondition");
        assert_eq!(
            (failure.kind(), failure.path()),
            (
                CoreTypeIntegrityFailureKind::InvalidDefinition,
                "functions.first.preconditions[0]"
            )
        );
        assert_target_refuses("ordered record that fails", target.as_ref());
    }

    /// Oracle: EDICT-CORE-FAIL-RECORD-001 has Core refuse an `orderedRecord`
    /// whose fields cannot fail. A precondition holds no `fail` and no source
    /// call, so every ordered record in one is such a record, wherever it
    /// stands and even with no fields.
    #[test]
    fn core_and_target_refuse_a_total_ordered_record_in_a_precondition() {
        let mut core_results = Vec::new();
        for (name, operand) in [
            ("operand", ordered_record(start())),
            ("under a field access", field_of(ordered_record(start()))),
            ("inside a record", record(ordered_record(start()))),
            ("empty", CoreExpr::OrderedRecord { fields: Vec::new() }),
        ] {
            let (core, target) = judge(itself(&operand));
            assert_target_refuses(name, target.as_ref());
            core_results.push((
                name,
                core.map_err(|failure| (failure.kind(), failure.path().to_owned())),
            ));
        }
        // Compared together, so one accepted input does not hide the others.
        let refused = Err((
            CoreTypeIntegrityFailureKind::InvalidDefinition,
            "functions.first.preconditions[0]".to_owned(),
        ));
        assert_eq!(
            core_results,
            [
                ("operand", refused.clone()),
                ("under a field access", refused.clone()),
                ("inside a record", refused.clone()),
                ("empty", refused),
            ]
        );
    }
}

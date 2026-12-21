use ambyte_syntax::{
    author_lawpack, compile_to_core, decode_lawpack_adapter, decode_lawpack_bundle, parse_module,
    prepare_lawpack_compilation, CompilerError, CompilerErrorKind, CompilerStage, CoreExpr,
    CoreModule, CoreValue, LawpackArtifactKind, LawpackAuthoringDefinition,
};

const SOURCE: &str = include_str!("../../../fixtures/lang/summarize-thread/summary.ambyte");
const PACK: &str = include_str!("../../../fixtures/lang/summarize-thread/lawpack.json");

fn compile(source: &str) -> Result<CoreModule, Vec<CompilerError>> {
    let definition: LawpackAuthoringDefinition = serde_json::from_str(PACK).unwrap();
    let authored = author_lawpack(&definition, &[]).unwrap();
    let manifest = authored.artifact(LawpackArtifactKind::Manifest).unwrap();
    let exports = authored.artifact(LawpackArtifactKind::Exports).unwrap();
    let adapter = authored.artifact(LawpackArtifactKind::Adapter).unwrap();
    let bundle = decode_lawpack_bundle(manifest.bytes(), exports.bytes()).unwrap();
    let adapter = decode_lawpack_adapter(&bundle, "echo.dpo@1", adapter.bytes()).unwrap();
    let module = parse_module(source).unwrap();
    let preparation = prepare_lawpack_compilation(&module, &bundle, &adapter).unwrap();
    compile_to_core(&module, preparation.compiler_context())
}

// Only the compiled extract's three expression forms are executable here.
// No host callbacks, implicit inputs or catch-all evaluation.
fn evaluate(expr: &CoreExpr, messages: [&str; 3]) -> String {
    match expr {
        CoreExpr::Field { base, field } if matches!(**base, CoreExpr::Local { .. }) => {
            let index = ["opening", "middle", "latest"]
                .iter()
                .position(|key| *key == field)
                .unwrap();
            messages[index].to_owned()
        }
        CoreExpr::Const(CoreValue::String(s)) => s.clone(),
        CoreExpr::Call { callee, args, .. } if callee == "core.string.concat" => {
            assert_eq!(args.len(), 2);
            evaluate(&args[0], messages) + &evaluate(&args[1], messages)
        }
        other => panic!("unexpected expression {other:?}"),
    }
}

#[test]
fn summarize_thread_contract() {
    let core = compile(SOURCE).unwrap();
    let intent = &core.intents["summarizeThread"];
    assert_eq!(
        intent.required_operation_profile,
        "continuum.profile.read-only/v1"
    );
    let budget = &intent.core_evaluation_budget;
    assert_eq!(budget.max_steps, 64);
    assert_eq!(budget.max_allocated_bytes, 4096);
    assert_eq!(budget.max_output_bytes, 4096);
    assert_eq!(intent.body.nodes.len(), 0);
    let CoreExpr::Record { fields } = &intent.body.result else {
        panic!("expected a summary record");
    };
    assert_eq!(fields.len(), 1);
    let summary = &fields["summary"];
    assert_eq!(
        evaluate(summary, ["Ship?", "private", "Yes"]),
        "Ship?...Yes"
    );
    let limit = "🦀".repeat(128);
    assert_eq!(evaluate(summary, [&limit, "", &limit]).chars().count(), 259);
}

fn denied(effect: &str) {
    let call = format!("thread.{effect}(input.opening)");
    let attack = format!("{call} else domain.Denied;");
    let source = SOURCE.replacen("return {", &format!("{attack}\n  return {{"), 1);
    let errors = compile(&source).unwrap_err();
    if effect == "sendMessage" {
        let diagnostic = format!("{errors:#?}");
        println!("{diagnostic}");
        let guide = include_str!("../../../fixtures/lang/summarize-thread/README.md");
        assert!(guide.contains(&diagnostic));
    }
    assert_eq!(errors.len(), 1);
    let cause = &errors[0];
    assert!(source[cause.span.start..cause.span.end].contains(&call));
    assert_eq!(cause.kind, CompilerErrorKind::MissingContextFact);
    assert_eq!(cause.stage, CompilerStage::TypeCheck);
}

#[test]
fn cannot_scan_database() {
    denied("scanDatabase");
}

#[test]
fn cannot_send_messages() {
    denied("sendMessage");
}

#[test]
fn cannot_edit_thread() {
    denied("editThread");
}

#[test]
fn cannot_buy_inference() {
    denied("buyInference");
}

#[test]
fn cannot_delete_account() {
    denied("deleteAccount");
}

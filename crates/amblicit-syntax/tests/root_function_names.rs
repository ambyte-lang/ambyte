//! The root module's functions keep their authored names in the linked Core;
//! imported helpers stay mangled (flyingrobots/echo#1233).
//!
//! A configuration pinned by digest names a function, such as a closure
//! selector, by its authored name. Linking must not rename it.
use amblicit_syntax::source_closure::{
    resolve_source_closure, source_module_digest, SourceClosureLimits,
};
use amblicit_syntax::source_linker::link_source_closure;
use amblicit_syntax::{CompilerContext, CoreBudget, CoreModule};

fn context() -> CompilerContext {
    CompilerContext::new()
        .with_operation_profile("p.read", "continuum.profile.read-only/v1")
        .with_budget(
            "p.small",
            CoreBudget {
                max_steps: 100_000,
                max_allocated_bytes: u64::MAX,
                max_output_bytes: u64::MAX,
            },
        )
}

fn compile(root_helper: &str, intent: &str) -> CoreModule {
    let library = "package library.closure@1; fn select(value: U64) -> U64 { return value; }";
    let digest = source_module_digest(library).unwrap();
    let source = format!(
        "package app.example@1; use module library.closure@1 digest \"{digest}\" as closure;\n\
         {root_helper}\n\
         type Input = {{ value: U64, }}; type Output = {{ value: U64, }};\n\
         intent {intent}(input: Input) returns Output profile p.read basis none budget <= p.small {{ \
         let chosen = select(input.value); let again = closure.select(chosen); return {{ value: again }}; }}"
    );
    let closure =
        resolve_source_closure(&source, &[library], SourceClosureLimits::default()).unwrap();
    link_source_closure(&closure)
        .expect("links")
        .compile(&context())
        .expect("compiles")
}

#[test]
fn a_root_function_keeps_its_authored_name_beside_an_imported_one_of_the_same_name() {
    let core = compile("fn select(value: U64) -> U64 { return value; }", "evaluate");
    let names: Vec<&str> = core.functions.keys().map(String::as_str).collect();
    assert!(
        names.contains(&"select"),
        "root select unmangled: {names:?}"
    );
    let imported: Vec<&&str> = names
        .iter()
        .filter(|name| name.starts_with("EdictLink_") && name.ends_with("_G_select"))
        .collect();
    assert_eq!(
        imported.len(),
        1,
        "the imported select stays mangled: {names:?}"
    );
}

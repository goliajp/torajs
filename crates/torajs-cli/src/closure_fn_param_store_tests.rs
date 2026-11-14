//! A closure called through `any` that stores its own fn-typed
//! parameter into an outer fn-typed binding takes its all-`any` twin,
//! so the boxed adapter never unboxes a resolving function into a
//! typed slot.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::{Function, Module};
use torajs_core::{check, lexer, parser, ssa_lower};

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    torajs_unit_build::run_ast_prelude(&mut ast).expect("prelude");
    torajs_unit_build::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

fn has_param(f: &Function, name: &str) -> bool {
    (f.params.iter()).any(|v| f.values[v.0 as usize].name.as_deref() == Some(name))
}

const FIXTURE: &str =
    include_str!("../../../conformance/cases/closure-fn-param-outer-write-001.ts");

#[test]
fn every_executor_handed_resolving_functions_is_twinned() {
    let m = lower(FIXTURE);
    let names: Vec<&str> = (m.funcs.iter())
        .filter(|f| f.name.starts_with("__closure_") && !f.name.contains("$$"))
        .filter(|f| has_param(f, "ok") && has_param(f, "no"))
        .map(|f| f.name.as_str())
        .collect();
    // v1, v2, v3, v5 and v6
    assert_eq!(names.len(), 5, "{names:?}");
    let untwinned: Vec<&&str> = (names.iter())
        .filter(|n| !m.funcs.iter().any(|f| f.name == format!("{n}$$anyws")))
        .collect();
    assert!(untwinned.is_empty(), "no twin: {untwinned:?}");
}

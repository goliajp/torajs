//! Which functions and class methods called through an `any` value get
//! an all-`any` twin. A slot that may not hold what such a call hands
//! it (a missing argument's `undefined`, another kind of value) is the
//! twin's to bind, by the same verdict a literal method is twinned by;
//! a slot that travels as `any` binds every argument itself.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::Module;
use torajs_core::{check, lexer, parser, ssa_lower};

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    crate::ast_pipeline::run_ast_prelude(&mut ast).expect("prelude");
    crate::ast_pipeline::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

/// (parameter as written, whether its function keeps a twin).
const SLOTS: &[(&str, bool)] = &[
    ("p: any", false),
    ("p: number | string", false),
    ("...p: any[]", false),
    ("p: bigint", true),
    ("p: Date", true),
    ("p: Map<string, number>", true),
    ("p: symbol", true),
    ("...p: number[]", true),
    ("...p: string[]", true),
];

fn source() -> String {
    let mut src = String::new();
    for (i, (p, _)) in SLOTS.iter().enumerate() {
        src += &format!("function f{i}({p}): number {{ return 0 }}\n");
        src += &format!("class C{i} {{ m({p}): number {{ return 0 }} }}\n");
        src += &format!("class S{i} {{ static s({p}): number {{ return 0 }} }}\n");
        src += &format!("{{ const g: any = f{i}; console.log(g()) }}\n");
        src += &format!("{{ const o: any = new C{i}(); console.log(o.m()) }}\n");
        src += &format!("{{ const k: any = S{i}; console.log(k.s()) }}\n");
    }
    src
}

#[test]
fn a_function_or_method_reached_through_any_is_twinned_for_each_lossy_slot() {
    let m = lower(&source());
    let has = |name: &str| m.funcs.iter().any(|f| f.name == name);
    for (i, (written, twin)) in SLOTS.iter().enumerate() {
        for name in [
            format!("f{i}$$anyws"),
            format!("__cmany_C{i}__m"),
            format!("__smany_S{i}__s"),
        ] {
            assert_eq!(has(&name), *twin, "`{written}`: `{name}` minted");
        }
    }
}

/// Without a call that may hand a method its arguments unchecked, no
/// method takes a twin for its slots alone.
#[test]
fn a_method_no_call_through_any_reaches_takes_no_twin_for_its_slots() {
    let mut src = String::new();
    for (i, (p, _)) in SLOTS.iter().enumerate() {
        src += &format!("class C{i} {{ m({p}): number {{ return 0 }} }}\n");
        src += &format!("class S{i} {{ static s({p}): number {{ return 0 }} }}\n");
        src += &format!("console.log(typeof new C{i}(), S{i}.name)\n");
    }
    let m = lower(&src);
    let twins: Vec<&str> = (m.funcs.iter())
        .map(|f| f.name.as_str())
        .filter(|n| n.starts_with("__cmany_") || n.starts_with("__smany_"))
        .collect();
    assert!(twins.is_empty(), "minted {twins:?}");
}

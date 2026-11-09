//! The declarations a small program keeps once the unnamed ones are
//! dropped: a change in the count means lowering now names more of the
//! runtime, or a name table grew, and wants a look.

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

/// The declarations `console.log(1)` keeps.
const KEPT: usize = 76;

#[test]
fn a_small_program_keeps_a_fixed_number_of_declarations() {
    let before = lower("console.log(1);\n");
    let mut m = before.clone();
    super::prune_unreachable(&mut m);
    let decls = |m: &Module| m.funcs.iter().filter(|f| f.is_declaration()).count();
    assert!(decls(&before) > 900, "lowering declared {}", decls(&before));
    assert_eq!(decls(&m), KEPT, "declarations kept of {}", decls(&before));
    let names = (torajs_egraph::func_ids::LOOKED_UP_BY_NAME.iter())
        .chain(&torajs_codegen::LOOKED_UP_BY_NAME);
    for name in names {
        let had = before.funcs.iter().any(|f| f.name == *name);
        let has = m.funcs.iter().any(|f| f.name == *name);
        assert_eq!(has, had, "{name}");
    }
}

#[test]
fn with_the_compaction_off_the_module_is_the_pruned_one() {
    let lowered = lower("console.log(1);\n");
    let mut pruned = lowered.clone();
    super::prune(&mut pruned, "pre-egraph");
    let mut off = lowered.clone();
    super::prune_then_compact(&mut off, true, false);
    assert_eq!(format!("{off:?}"), format!("{pruned:?}"));
    let mut on = lowered;
    super::prune_then_compact(&mut on, true, true);
    assert!(on.funcs.len() < pruned.funcs.len());
}

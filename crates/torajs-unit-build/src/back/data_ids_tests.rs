//! A user global spelled like a function's value cell: two data
//! globals of one name stay two through the lowering, the link's
//! spelling and the placement.

use std::collections::BTreeSet;

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::{DataGlobalKind, DataId, GlobalTarget, InstKind, Module};
use torajs_core::{check, lexer, parser, ssa_lower};
use torajs_link::user_data_globals_layout::compute_user_data_globals_layout;

const NAME: &str = "__fncell___forward_f";

const SRC: &str = "let __fncell___forward_f: number = 5;\n\
    function f(n: number): number { return n * 2; }\n\
    function peek(): number { return __fncell___forward_f; }\n\
    const fs: Array<(n: number) => number> = [f];\n\
    console.log(fs[0](4), peek());\n";

fn lower(src: &str) -> Module {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    crate::run_ast_prelude(&mut ast).expect("prelude");
    crate::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    let artifacts = check::check_with_arity(&ast).expect("fixture checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS)
}

/// The data globals the module's code addresses, as bindings and as
/// function-value cells.
fn addressed(m: &Module) -> (BTreeSet<DataId>, BTreeSet<DataId>) {
    let (mut bindings, mut cells) = (BTreeSet::new(), BTreeSet::new());
    let insts = (m.funcs.iter().flat_map(|f| &f.blocks)).flat_map(|b| &b.insts);
    for inst in insts {
        match &inst.kind {
            InstKind::GlobalRef(GlobalTarget::Data(d)) => bindings.insert(*d),
            InstKind::GlobalRef(GlobalTarget::FnCell(d)) => cells.insert(*d),
            _ => false,
        };
    }
    (bindings, cells)
}

#[test]
fn a_binding_and_a_function_cell_of_one_name_are_two_slots() {
    let m = lower(SRC);
    let named: Vec<usize> = (m.data_globals.iter().enumerate())
        .filter(|(_, g)| g.name == NAME)
        .map(|(i, _)| i)
        .collect();
    let [binding, cell] = named[..] else {
        panic!("two data globals named `{NAME}`, found {named:?}");
    };
    assert_eq!(m.data_globals[binding].kind, DataGlobalKind::Binding);
    assert!(matches!(
        m.data_globals[cell].kind,
        DataGlobalKind::FnCell { naked: false, .. }
    ));
    // the user's reads and writes address the binding, the function's
    // value its cell
    let (bindings, cells) = addressed(&m);
    assert!(bindings.contains(&DataId(binding as u32)));
    assert!(cells.contains(&DataId(cell as u32)));
    assert!(bindings.is_disjoint(&cells));

    let entries = super::tables::build_data_globals(&m);
    let spelled = |i: usize| entries[i].sym.spelled().to_string();
    assert_eq!(spelled(binding), format!("%%data.{binding}"));
    assert_eq!(spelled(cell), format!("%%data.{cell}"));
    let layout = compute_user_data_globals_layout(&entries, 0x1_0000_8000);
    assert_ne!(layout.entries[binding].vaddr, layout.entries[cell].vaddr);
}

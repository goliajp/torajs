//! The printed part of an injected generic class declared under a
//! hidden name: its placeholder row and every specialization row
//! show the global name, and a program's own classes keep theirs.

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ssa::Module;
use torajs_core::{check, lexer, parser, ssa_lower};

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

/// The `shown` range of every class-name entry whose name is `name`.
fn shown_of(src: &str, name: &str) -> Vec<(u32, u32)> {
    let module = lower(src);
    let mut strings = Vec::new();
    let entries = super::tables::build_class_names(&module, &mut strings);
    entries
        .iter()
        .filter(|e| {
            strings
                .iter()
                .any(|s| *s.sym.symbol() == e.name_ptr_sym && s.bytes == name.as_bytes())
        })
        .map(|e| e.shown)
        .collect()
}

const OWN_READABLE: &str = "class ReadableStream {}\n\
    const r: any = new CompressionStream(\"gzip\").readable;\n\
    console.log(r.constructor.name);\n\
    console.log(r);\n";

const OWN_GENERIC_READABLE: &str = "class ReadableStream<T = number> {\n\
    mine: T | undefined = undefined;\n\
    }\n\
    const r: any = new CompressionStream(\"gzip\").readable;\n\
    const u: any = new ReadableStream<string>();\n\
    console.log(r);\n\
    console.log(u);\n";

const OWN_DUNDER_GENERIC: &str = "class ReadableStream {}\n\
    class __WritableStream<T = number> {\n\
    mine: T | undefined = undefined;\n\
    }\n\
    const r: any = new CompressionStream(\"gzip\").readable;\n\
    const u: any = new __WritableStream<string>();\n\
    console.log(r);\n\
    console.log(u);\n\
    console.log(u.constructor);\n";

#[test]
fn a_hidden_generic_class_shows_its_global_name_on_every_row() {
    let shown = shown_of(OWN_READABLE, "__ReadableStream");
    assert!(shown.len() >= 2, "rows {shown:?}");
    assert!(shown.iter().all(|s| *s == (2, 14)), "rows {shown:?}");
}

#[test]
fn beside_the_programs_own_generic_class_the_hidden_one_still_shows_its_global_name() {
    let hidden = shown_of(OWN_GENERIC_READABLE, "__ReadableStream");
    assert!(!hidden.is_empty());
    assert!(hidden.iter().all(|s| *s == (2, 14)), "rows {hidden:?}");
    let own = shown_of(OWN_GENERIC_READABLE, "ReadableStream");
    assert!(!own.is_empty());
    assert!(own.iter().all(|s| *s == (0, 0)), "rows {own:?}");
}

#[test]
fn a_programs_own_dunder_generic_class_keeps_its_name() {
    let own = shown_of(OWN_DUNDER_GENERIC, "__WritableStream");
    assert!(!own.is_empty());
    assert!(own.iter().all(|s| *s == (0, 0)), "rows {own:?}");
}

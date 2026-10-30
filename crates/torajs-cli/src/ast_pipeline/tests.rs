use torajs_core::{lexer, parser};

/// The lifted closures whose return type the context seeded, after
/// the full AST pipeline ran over `src`.
fn contextual_ret_fns(src: &str) -> usize {
    let tokens = lexer::tokenize(src).expect("fixture lexes");
    let mut ast = parser::parse(src, &tokens).expect("fixture parses");
    ast.source = src.to_string();
    ast.warm_newline_cache();
    super::run_ast_prelude(&mut ast).expect("prelude");
    super::run_ast_desugar_pipeline(&mut ast).expect("desugar");
    // a callback's view twin (`$$rview`) carries the seed too
    ast.contextual_ret_fns
        .iter()
        .filter(|n| !n.contains("$$"))
        .count()
}

#[test]
fn a_seeded_callback_return_is_recorded_as_contextual() {
    let src = r#"console.log("abc".replace(/b/, (m) => m + m));"#;
    assert_eq!(contextual_ret_fns(src), 1);
}

#[test]
fn a_user_written_callback_return_is_not_contextual() {
    let src = r#"console.log("abc".replace(/b/, (m: string): string => m + m));"#;
    assert_eq!(contextual_ret_fns(src), 0);
}

/// The pre-resolve gates' exit status over a `.tsx` source.
fn tsx_gate(src: &str) -> Result<(), u8> {
    let d = torajs_core::dialect::Dialect::Tsx;
    let tokens = lexer::tokenize_as(src, false, d).expect("fixture lexes");
    let mut ast = parser::parse_program(src, &tokens, false, d).expect("fixture parses");
    super::run_pre_resolve_gates(&mut ast)
}

#[test]
fn jsx_without_the_classic_runtime_stays_unsupported() {
    assert_eq!(tsx_gate("/** @jsx h */ const e = <a />;"), Err(3));
    assert_eq!(
        tsx_gate("/** @jsxRuntime automatic */ const e = <a />;"),
        Err(3)
    );
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ const e = <a />;"),
        Ok(())
    );
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ class C { m() { return <this.Row />; } }"),
        Err(3)
    );
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ const e = <a __proto__={null} />;"),
        Err(3)
    );
}

mod iface;
mod reduce_acc;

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
fn jsx_lowers_through_either_runtime() {
    assert_eq!(tsx_gate("/** @jsx h */ const e = <a />;"), Ok(()));
    assert_eq!(
        tsx_gate("/** @jsxRuntime automatic */ const e = <a />;"),
        Ok(())
    );
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ const e = <a />;"),
        Ok(())
    );
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ class C { m() { return <this.Row />; } }"),
        Err(3)
    );
    assert_eq!(tsx_gate("class C { m() { return <this.Row />; } }"), Err(3));
    assert_eq!(
        tsx_gate("/** @jsxRuntime classic */ const e = <a __proto__={null} />;"),
        Err(3)
    );
}

/// A file with JSX and no runtime pragma imports `react`; where no
/// `react` resolves, that is the resolver's loud error, never a
/// silent fall back to the classic factory.
#[test]
fn the_automatic_runtime_needs_its_import_source() {
    let dir = std::env::temp_dir().join(format!("tr-jsx-auto-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("main.tsx");
    let src = "console.log(<div />);\n";
    std::fs::write(&entry, src).unwrap();
    let d = torajs_core::dialect::Dialect::Tsx;
    let tokens = lexer::tokenize_as(src, false, d).expect("fixture lexes");
    let mut ast = parser::parse_program(src, &tokens, false, d).expect("fixture parses");
    ast.source = src.to_string();
    super::run_pre_resolve_gates(&mut ast).expect("the element lowers");
    let err = torajs_core::modules::resolve_imports(
        &mut ast,
        &dir,
        Some(&entry),
        torajs_core::modules::DEFAULT_CONDITIONS,
    )
    .unwrap_err();
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(err.contains("react/jsx-dev-runtime"), "{err}");
}

mod dts;
mod error_class_refs;
mod gen_fields;
mod iface;
mod node_child_process;
mod node_os;
mod reduce_acc;
mod then_receiver;

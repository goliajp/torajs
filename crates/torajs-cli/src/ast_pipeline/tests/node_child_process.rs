//! The built-in `child_process` module checks on a host target and is
//! named as unavailable on a target without one; its source goes
//! through the whole desugar chain, as its classes need.

use std::path::Path;

use torajs_core::{lexer, parser};

const SRC: &str =
    "import { execSync } from \"node:child_process\";\nconsole.log(execSync(\"true\"));\n";

/// `tr check` over `SRC` for `target`: the stage's error message, if any.
fn check_for(tag: &str, target: &str) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("tr-nodecp-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("main.ts");
    std::fs::write(&entry, SRC).unwrap();
    let tokens = lexer::tokenize(SRC).expect("fixture lexes");
    let mut ast = parser::parse(SRC, &tokens).expect("fixture parses");
    ast.source = SRC.to_string();
    ast.warm_newline_cache();
    ast.host_target = torajs_target::TargetSpec::lookup(target);
    let resolved = torajs_core::modules::resolve_imports(
        &mut ast,
        &dir,
        Some(Path::new(&entry)),
        torajs_core::modules::DEFAULT_CONDITIONS,
    );
    std::fs::remove_dir_all(&dir).unwrap();
    resolved?;
    super::super::run_ast_prelude(&mut ast).map_err(|_| "prelude".to_string())?;
    super::super::run_ast_desugar_pipeline(&mut ast).map_err(|_| "desugar".to_string())?;
    torajs_core::check::check_with_arity(&ast).map(|_| ())
}

#[test]
fn a_target_without_a_host_names_the_child_process_module() {
    let err = check_for("wasm", "wasm32-unknown-unknown").unwrap_err();
    assert!(
        err.contains("error[host]: `child_process` is not available"),
        "{err}"
    );
    check_for("darwin", "aarch64-apple-darwin").unwrap();
}

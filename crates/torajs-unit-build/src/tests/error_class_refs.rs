//! No pass after the error class injection names a class of the
//! hierarchy: the injection decides which classes a program gets from
//! the references it reads, so a reference planted afterwards names a
//! class nothing declares. Run over the single-file conformance cases.

use std::path::{Path, PathBuf};

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::ast::{self, Ast, Expr};
use torajs_core::dialect::Dialect;
use torajs_core::{check, lexer, modules, parser, ssa_lower};

/// The cases the walk must reach at least, so that an emptied or moved
/// corpus fails instead of passing on nothing.
const MIN_SOURCES: usize = 5000;

/// `src` (the file `path`) through the front of `tr build` up to the
/// end of the desugar chain; `None` when a stage refuses it.
fn desugared(path: &Path, src: &str) -> Option<Ast> {
    let tokens = lexer::tokenize_as(src, false, Dialect::Ts).ok()?;
    let mut ast = parser::parse_program(src, &tokens, false, Dialect::Ts).ok()?;
    ast.source = src.to_string();
    ast.warm_newline_cache();
    crate::run_pre_resolve_gates(&mut ast).ok()?;
    let dir = path.parent()?;
    modules::resolve_imports(&mut ast, dir, Some(path), modules::DEFAULT_CONDITIONS).ok()?;
    crate::run_ast_prelude(&mut ast).ok()?;
    crate::run_ast_desugar_pipeline(&mut ast).ok()?;
    Some(ast)
}

/// The top-level `.ts` cases that import nothing.
fn single_file_cases() -> Vec<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("conformance cases")
        .map(|e| e.expect("dir entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "ts"))
        .filter(|p| {
            let src = std::fs::read_to_string(p).expect("case reads");
            !src.contains("import") && !src.contains("require(")
        })
        .collect();
    out.sort();
    out
}

/// What one case gave: whether it reached the end of the chain, whether
/// the injection decided for it, how many classes it injected, and the
/// classes it leaves unclaimed.
struct Seen {
    path: PathBuf,
    ran: bool,
    decided: bool,
    injected: usize,
    unclaimed: Vec<&'static str>,
}

fn walk(paths: &[PathBuf]) -> Vec<Seen> {
    paths
        .iter()
        .map(|path| {
            let src = std::fs::read_to_string(path).expect("case reads");
            match desugared(path, &src) {
                Some(ast) => Seen {
                    path: path.clone(),
                    ran: true,
                    decided: ast.error_class_verdict.decided,
                    injected: ast.injected_error_classes.len(),
                    unclaimed: ast::unclaimed_error_class_references(&ast),
                },
                None => Seen {
                    path: path.clone(),
                    ran: false,
                    decided: false,
                    injected: 0,
                    unclaimed: Vec::new(),
                },
            }
        })
        .collect()
}

#[test]
fn no_pass_after_the_injection_names_a_class_of_the_hierarchy() {
    let paths = single_file_cases();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get().min(8));
    let chunk = paths.len().div_ceil(threads).max(1);
    let seen: Vec<Seen> = std::thread::scope(|s| {
        let handles: Vec<_> = paths
            .chunks(chunk)
            .map(|part| {
                std::thread::Builder::new()
                    // the parser and the desugar recurse as deep as the
                    // program nests, as `tr` does on its own large stack
                    .stack_size(256 << 20)
                    .spawn_scoped(s, move || walk(part))
                    .expect("thread starts")
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("walk thread"))
            .collect()
    });
    let ran = seen.iter().filter(|c| c.ran).count();
    let decided = seen.iter().filter(|c| c.ran && c.decided).count();
    let injecting = seen.iter().filter(|c| c.injected > 0).count();
    let bad: Vec<String> = seen
        .iter()
        .filter(|c| !c.unclaimed.is_empty())
        .map(|c| format!("{}: {:?}", c.path.display(), c.unclaimed))
        .collect();
    println!(
        "error class refs: cases={} ran={ran} decided={decided} injecting={injecting} unclaimed={}",
        paths.len(),
        bad.len()
    );
    assert!(
        ran >= MIN_SOURCES,
        "only {ran} cases reached the end of the desugar chain"
    );
    assert_eq!(
        decided, ran,
        "the injection decided for every case that ran"
    );
    assert!(
        bad.is_empty(),
        "{} cases name a class no one declares:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// The measure can fail: a factory call planted after the injection,
/// in a program that names no class, is reported.
#[test]
fn a_reference_planted_after_the_injection_is_reported() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
    let mut ast = desugared(&path, "console.log(1);\n").expect("the program compiles");
    assert!(ast::unclaimed_error_class_references(&ast).is_empty());
    ast.add_expr(Expr::Ident("__new_ReferenceError".to_string()));
    assert_eq!(
        ast::unclaimed_error_class_references(&ast),
        vec!["ReferenceError"]
    );
}

/// A program that can observe the instance and calls the dead-zone
/// raiser: the injection gives it `ReferenceError`.
const OBSERVED_RAISE: &str = "function f(a = b, b = 1) {\n  return a;\n}\n\
try {\n  f();\n} catch (e) {\n  console.log(\"caught\");\n}\n";

/// `src` desugared, with `edit` applied, checked and lowered.
fn lowered(src: &str, edit: impl FnOnce(&mut Ast)) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs");
    let mut ast = desugared(&path, src).expect("the program compiles");
    assert!(ast.error_class_verdict.observable);
    assert!(ast.injected_error_classes.contains("ReferenceError"));
    edit(&mut ast);
    let artifacts = check::check_with_arity(&ast).expect("the program checks");
    ssa_lower::lower_with_arity(&ast, &artifacts, Arm64::FACTS);
}

#[test]
fn a_raise_with_its_class_injected_lowers() {
    lowered(OBSERVED_RAISE, |_| {});
}

/// The lowering's own check can fail: the same program with the class
/// taken out of the injected set stops with a compiler error.
#[test]
#[should_panic(expected = "ReferenceError was not injected")]
fn a_raise_without_its_class_in_an_observable_program_stops_the_lowering() {
    lowered(OBSERVED_RAISE, |ast| {
        ast.injected_error_classes.remove("ReferenceError");
    });
}

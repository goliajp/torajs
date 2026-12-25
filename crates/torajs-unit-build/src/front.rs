//! The front half of `tr build` and `tr run` past reading the entry
//! file: lex, parse, desugar and check it, then lower it to SSA.

use std::collections::{BTreeSet, HashSet};
use std::process::ExitCode;

use crate::emit_sigs::Decls;
use crate::entry::{base_dir_for, dialect_of, sloppy_goal_for};
use torajs_core::ast::unit_marks::UnitSpec;
use torajs_core::ssa::{Module, TargetFacts};
use torajs_core::{check, lexer, modules, parser, ssa_lower};
use torajs_link::phase_timer::PhaseTimer;

/// What the command line sets for the front half.
pub struct Front<'a> {
    /// The target compiled for (`None`: the host): its profile decides
    /// which host globals the program may name.
    pub target: Option<&'static torajs_target::TargetSpec>,
    /// The package `exports` / `imports` conditions the imports
    /// resolve under (`conditions_arg::with_defaults`).
    pub conditions: &'a [&'a str],
    /// What every file's JSX pragmas start from (`jsx_base`).
    pub jsx: torajs_core::ast::JsxConfig,
    /// The `tr test` patterns a `test` module bakes in (none outside
    /// `tr test`).
    pub test_patterns: &'a modules::test_patterns::TestPatterns,
    /// The `Error` hierarchy's unit tr carries for `target`, which a
    /// program links under `TORAJS_BUILTIN_UNITS=error`.
    pub error_unit: Option<&'static [u8]>,
    /// Whether each module's `import.meta` paths sit beside the running
    /// executable (an executable that outlives its sources) rather than
    /// name the module's source file.
    pub paths_beside_executable: bool,
    /// Whether the program compiles source strings at run time
    /// (`Ast::compiles_strings`).
    pub compiles_strings: bool,
}

/// Lower the entry file `input`, whose text is `src`. `deps`, when
/// given, receives the files the imports resolved to (the entry and
/// builtin modules aside), as `tr watch` watches them; `t` has timed
/// reading the file.
pub fn lower_source(
    input: &str,
    src: &str,
    front: &Front,
    target: TargetFacts,
    (deps, t): (Option<&mut Vec<std::path::PathBuf>>, PhaseTimer),
) -> Result<Module, ExitCode> {
    lower(input, src, (front, None), target, (deps, t)).map(|(m, _)| m)
}

/// [`lower_source`] for the program `src` names `input`, compiled as
/// the unit `unit` when there is one, with the declarations the unit's
/// signature rows read.
pub(crate) fn lower(
    input: &str,
    src: &str,
    (front, unit): (&Front, Option<&UnitSpec>),
    target: TargetFacts,
    (deps, mut t): (Option<&mut Vec<std::path::PathBuf>>, PhaseTimer),
) -> Result<(Module, Option<Decls>), ExitCode> {
    // annexB §B.1.3 — Script-only, and the goal is knowable here (same
    // extension mapping the AST bit is stamped from, a few lines down).
    let sloppy_goal = sloppy_goal_for(input);
    let dialect = dialect_of(Some(std::path::Path::new(input)));
    let tokens = lexer::tokenize_as(src, sloppy_goal, dialect).map_err(|e| {
        eprintln!("lex error: {e}");
        ExitCode::from(1)
    })?;
    t.tick("lex");
    let mut deps = deps;
    let mut twins = HashSet::new();
    let mut printed = Vec::new();
    let ((module, decls), missing) = settle_shells(|shells| {
        let (ast, artifacts, warnings) = check_settled(
            input,
            src,
            &tokens,
            (sloppy_goal, unit),
            (&mut twins, shells),
            front,
            (deps.as_deref_mut(), &mut t),
        )?;
        // before lowering: a lowering that refuses the program exits the
        // process, and the warnings must already be out
        print_new_warnings(warnings, &mut printed, input);
        let decls = unit.map(|_| Decls::of(&artifacts.5.mono_ast));
        // a panic below is reported and exits from the process-wide hook
        // (`panic_report`), here as anywhere else in the compiler
        let module = ssa_lower::lower_with_arity(&ast, &artifacts, target);
        t.tick("ssa_lower");
        let asked = module.shell_requests.clone();
        Ok(((module, decls), asked))
    })?;
    ssa_lower::shell_request::report_missing(input, &missing);
    Ok((module, decls))
}

/// Print the warnings of one compile that no earlier compile of the
/// same program printed, in the check's order, and add them to
/// `printed`. Non-fatal: the program still compiles and runs, spec
/// semantics taking over at run time; the `warning:` prefix stays
/// outside the test262 verdict classifier's compile-reject set.
fn print_new_warnings(warnings: Vec<String>, printed: &mut Vec<String>, input: &str) {
    // a warning repeated within one compile prints each time, as the
    // check reported it; only earlier compiles' warnings are skipped
    let earlier = printed.len();
    for w in warnings {
        if !printed[..earlier].contains(&w) {
            crate::entry::print_warning(&w, input);
            printed.push(w);
        }
    }
}

/// `compile` with the shells its lowering asks for, until it asks for
/// none it was not compiled with: a run-time address lookup finds a
/// function's object through its shell, and only the lowering knows
/// which addresses meet one (`ssa_lower::shell_request`). The set only
/// grows and is bounded by the program's functions; a program whose
/// lowering asks for nothing compiles once. Answers the last compile
/// and what it still asks for, the shells the check could not mint.
pub(crate) fn settle_shells<T>(
    mut compile: impl FnMut(&BTreeSet<String>) -> Result<(T, BTreeSet<String>), ExitCode>,
) -> Result<(T, BTreeSet<String>), ExitCode> {
    let mut shells = BTreeSet::new();
    loop {
        let (out, asked) = compile(&shells)?;
        if asked.is_subset(&shells) {
            return Ok((out, asked));
        }
        shells.extend(asked);
    }
}

/// [`check_program`] until the check asks for no generator twin the
/// desugar was not seeded with.
fn check_settled(
    input: &str,
    src: &str,
    tokens: &[lexer::Spanned],
    (sloppy_goal, unit): (bool, Option<&UnitSpec>),
    (requests, shells): (&mut HashSet<String>, &BTreeSet<String>),
    front: &Front,
    (mut deps, t): (Option<&mut Vec<std::path::PathBuf>>, &mut PhaseTimer),
) -> Result<(torajs_core::ast::Ast, check::CheckArtifacts, Vec<String>), ExitCode> {
    // A direct call handing a generator an `any` argument is known only
    // once checked, and the generator's all-`any` twin is cut by the
    // desugar: such a program compiles again with the twins it asked
    // for. The set only grows and is bounded by the generators; it is
    // kept across the recompiles that ask for shells.
    loop {
        let (ast, artifacts, warnings) = check_program(
            input,
            src,
            tokens,
            (sloppy_goal, unit),
            (&*requests, shells),
            front,
            (deps.as_deref_mut(), &mut *t),
        )?;
        let asked = &artifacts.5.mono_ast.recompile_requests;
        if asked.is_subset(requests) {
            return Ok((ast, artifacts, warnings));
        }
        requests.extend(asked.iter().cloned());
    }
}

/// Parse, desugar and check `src`, the desugar seeded with the
/// generator twins a previous check asked for and the check with the
/// shells a previous lowering asked for.
fn check_program(
    input: &str,
    src: &str,
    tokens: &[lexer::Spanned],
    (sloppy_goal, unit): (bool, Option<&UnitSpec>),
    (requests, shells): (&HashSet<String>, &BTreeSet<String>),
    front: &Front,
    (deps, t): (Option<&mut Vec<std::path::PathBuf>>, &mut PhaseTimer),
) -> Result<(torajs_core::ast::Ast, check::CheckArtifacts, Vec<String>), ExitCode> {
    let dialect = dialect_of(Some(std::path::Path::new(input)));
    let mut ast = parser::parse_program_asked(src, tokens, sloppy_goal, dialect, requests)
        .map_err(|e| {
            eprintln!("parse error: {e}");
            ExitCode::from(1)
        })?;
    ast.source = src.to_string();
    ast.shell_requests = shells.clone();
    ast.warm_newline_cache();
    // goal bit from the input extension (bun mapping: `.cts` = CommonJS sloppy)
    ast.sloppy_script_goal = sloppy_goal;
    ast.compiles_strings = front.compiles_strings;
    ast.jsx_base = front.jsx.clone();
    ast.host_target = front.target;
    // before the walk, which reads it to mark the unit's exports
    ast.units.unit = unit.cloned();
    ast.units.error_stub_mut().carried = front.error_unit;
    // Goal-triage gates that must beat the resolver's diagnostics —
    // see the crate root.
    crate::run_pre_resolve_gates(&mut ast).map_err(ExitCode::from)?;
    t.tick("parse");
    let base_dir = base_dir_for(input);
    let entry = (input != "-").then(|| std::path::Path::new(input));
    let files = resolve_imports(&mut ast, &base_dir, entry, front).map_err(|e| {
        eprintln!("import error: {e}");
        ExitCode::from(1)
    })?;
    if let Some(deps) = deps {
        deps.clear();
        deps.extend(files.into_iter().map(|(path, _)| path));
    }
    t.tick("resolve_imports");

    // Raw-AST early-error gates + the pre-chain passes — see
    // the crate root.
    crate::run_ast_prelude(&mut ast).map_err(|()| ExitCode::from(1))?;
    // Shared 31-pass desugar chain — see the crate root for the
    // per-pass ordering notes.
    crate::run_ast_desugar_pipeline(&mut ast).map_err(|()| ExitCode::from(1))?;
    t.tick("desugar");

    let (artifacts, warnings) = check::check_with_arity_warn(&ast).map_err(|e| {
        crate::entry::print_type_error(&e, input);
        ExitCode::from(1)
    })?;
    t.tick("check");
    Ok((ast, artifacts, warnings))
}

/// The imports of `ast` resolved, a `test` module among them reading
/// `front`'s test patterns and each `import.meta` placing its paths as
/// `front` says.
fn resolve_imports(
    ast: &mut torajs_core::ast::Ast,
    base_dir: &std::path::Path,
    entry: Option<&std::path::Path>,
    front: &Front,
) -> Result<Vec<(std::path::PathBuf, Vec<u8>)>, String> {
    let beside = front.paths_beside_executable;
    modules::test_patterns::with_test_patterns(front.test_patterns, || {
        modules::import_meta::with_paths_beside_executable(beside, || {
            modules::resolve_imports(ast, base_dir, entry, front.conditions)
        })
    })
}

#[cfg(test)]
mod tests;

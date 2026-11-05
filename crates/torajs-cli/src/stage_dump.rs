//! `tr tokenize|parse|check|ssa`: run the front end on one file up to
//! a stage and print what that stage produced.

use std::path::Path;
use std::process::ExitCode;

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::{check, lexer, modules, parser, ssa_lower};

use crate::util::{self, base_dir_for, read_source};
use crate::{ast_pipeline, target_cpu};

#[derive(Clone, Copy)]
pub(crate) enum Stage {
    Tokenize,
    Parse,
    Check,
    Ssa,
}

pub(crate) fn run_pipeline(file_arg: Option<&String>, stage: Stage) -> ExitCode {
    let path = match file_arg {
        Some(p) => p,
        None => {
            eprintln!("error: missing file argument (use `-` for stdin)");
            return ExitCode::from(2);
        }
    };
    let src = match read_source(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let base_dir = base_dir_for(path);
    let entry = (path != "-").then(|| Path::new(path));
    let requests = std::collections::HashSet::new();
    let sloppy_goal = util::sloppy_goal_for(path);
    pipeline(&src, &base_dir, entry, stage, sloppy_goal, &requests)
}

fn pipeline(
    src: &str,
    base_dir: &Path,
    entry: Option<&Path>,
    stage: Stage,
    sloppy_goal: bool,
    requests: &std::collections::HashSet<String>,
) -> ExitCode {
    // annexB §B.1.3 HTML-like comments are Script-only, and the goal is
    // knowable here — it comes from the input extension. The lexer has
    // had the Script-goal stream all along; nothing but the eval channel
    // was reaching it, because a whole program used to be a module by
    // assumption.
    let tokens = match lexer::tokenize_as(src, sloppy_goal, util::dialect_of(entry)) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("lex error: {e}");
            return ExitCode::from(1);
        }
    };
    if matches!(stage, Stage::Tokenize) {
        for t in &tokens {
            println!("{:?} @ {}..{}", t.token, t.span.start, t.span.end);
        }
        return ExitCode::SUCCESS;
    }

    let mut ast = match parser::parse_program(src, &tokens, sloppy_goal, util::dialect_of(entry)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("parse error: {e}");
            return ExitCode::from(1);
        }
    };
    // v0.3 #4 DWARF — retain source bytes so byte_to_line_col can
    // resolve Expr spans into DILocation values during codegen and
    // during runtime panic backtraces.
    ast.source = src.to_string();
    ast.warm_newline_cache();
    // RFC 20260810-sloppy-goal-arguments S1 — goal bit from the input
    // extension (bun mapping: `.cts` = CommonJS sloppy).
    ast.sloppy_script_goal = sloppy_goal;
    ast.generator_twin_requests = requests.clone();
    // Goal-triage gates that must beat the resolver's diagnostics —
    // see ast_pipeline.rs.
    if let Err(code) = ast_pipeline::run_pre_resolve_gates(&mut ast) {
        return ExitCode::from(code);
    }
    // K.2 — resolve cross-file imports BEFORE the desugar pipeline so
    // imported decls go through the same downstream passes (class
    // desugar, arrow lift, etc.) as same-file decls.
    if let Err(e) = modules::resolve_imports(&mut ast, base_dir, entry, modules::DEFAULT_CONDITIONS)
    {
        eprintln!("import error: {e}");
        return ExitCode::from(1);
    }
    // Raw-AST early-error gates + the pre-chain passes — see
    // ast_pipeline.rs.
    if ast_pipeline::run_ast_prelude(&mut ast).is_err() {
        return ExitCode::from(1);
    }
    // Shared 31-pass desugar chain — see ast_pipeline.rs for the
    // per-pass ordering notes.
    if ast_pipeline::run_ast_desugar_pipeline(&mut ast).is_err() {
        return ExitCode::from(1);
    }
    if matches!(stage, Stage::Parse) {
        ast.print();
        return ExitCode::SUCCESS;
    }

    let artifacts = match check::check_with_arity(&ast) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("type error: {e}");
            return ExitCode::from(1);
        }
    };
    // the generator twins this check asked for: compile again with
    // them seeded, as `tr build` does (`cmd_build::lower_to_ssa`)
    let asked = &artifacts.5.mono_ast.generator_twin_requests;
    if !asked.is_subset(requests) {
        let mut seeded = requests.clone();
        seeded.extend(asked.iter().cloned());
        return pipeline(src, base_dir, entry, stage, sloppy_goal, &seeded);
    }
    if matches!(stage, Stage::Check) {
        return ExitCode::SUCCESS;
    }
    let facts = match target_cpu::host(Arm64::FACTS) {
        Ok(f) => f,
        Err(code) => return code,
    };
    ssa_lower::lower_with_arity(&ast, &artifacts, facts).print();
    ExitCode::SUCCESS
}

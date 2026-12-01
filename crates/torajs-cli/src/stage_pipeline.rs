//! `tr tokenize` / `parse` / `check` / `ssa`: one source file run
//! through the front end up to the named stage, printing that stage's
//! output.

use std::{path::Path, process::ExitCode};

use torajs_codegen::isa::{Arm64, Isa};
use torajs_core::{check, lexer, modules, parser, ssa_lower};
use torajs_target::{Profile, TargetSpec};

use crate::util::{self, base_dir_for, read_source};
use torajs_unit_build as ast_pipeline;

#[derive(Clone, Copy)]
pub(crate) enum Stage {
    Tokenize,
    Parse,
    Check,
    Ssa,
    /// `tr check --print-modules`: the module records, once imports
    /// are resolved
    Modules,
}

/// The stage commands other than `tr check` take no flags and resolve
/// imports as a native program does.
pub(crate) fn run_pipeline(file_arg: Option<&String>, stage: Stage) -> ExitCode {
    run_pipeline_with(
        file_arg.map(String::as_str),
        stage,
        None,
        Profile::Native.conditions(),
    )
}

pub(crate) fn run_pipeline_with(
    file_arg: Option<&str>,
    stage: Stage,
    target: Option<&'static TargetSpec>,
    conditions: &[&str],
) -> ExitCode {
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
    let run = Run {
        src: &src,
        base_dir: &base_dir,
        entry,
        target,
        conditions,
        stage,
        sloppy_goal,
    };
    pipeline(&run, &requests)
}

/// What one run of the front end reads besides the generator twins it
/// is seeded with.
struct Run<'a> {
    src: &'a str,
    base_dir: &'a Path,
    entry: Option<&'a Path>,
    target: Option<&'static TargetSpec>,
    conditions: &'a [&'a str],
    stage: Stage,
    sloppy_goal: bool,
}

fn pipeline(run: &Run, requests: &std::collections::HashSet<String>) -> ExitCode {
    let &Run {
        src,
        base_dir,
        entry,
        target,
        conditions,
        stage,
        sloppy_goal,
    } = run;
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

    let dialect = util::dialect_of(entry);
    let mut ast = match parser::parse_program_asked(src, &tokens, sloppy_goal, dialect, requests) {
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
    ast.host_target = target;
    // Goal-triage gates that must beat the resolver's diagnostics —
    // see ast_pipeline.rs.
    if let Err(code) = ast_pipeline::run_pre_resolve_gates(&mut ast) {
        return ExitCode::from(code);
    }
    // K.2 — resolve cross-file imports BEFORE the desugar pipeline so
    // imported decls go through the same downstream passes (class
    // desugar, arrow lift, etc.) as same-file decls.
    if matches!(stage, Stage::Modules) {
        ast.modules = Some(Default::default());
    }
    if let Err(e) = modules::resolve_imports(&mut ast, base_dir, entry, conditions) {
        eprintln!("import error: {e}");
        return ExitCode::from(1);
    }
    if let (Stage::Modules, Some(t)) = (stage, &ast.modules) {
        return match crate::cmd_check::print_modules::render(t, base_dir) {
            Ok(s) => {
                print!("{s}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("import error: {e}");
                ExitCode::from(1)
            }
        };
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

    let (artifacts, warnings) = match check::check_with_arity_warn(&ast) {
        Ok(a) => a,
        Err(e) => {
            let path = entry.map_or("-".into(), |p| p.to_string_lossy());
            util::print_type_error(&e, &path);
            return ExitCode::from(1);
        }
    };
    // the generator twins this check asked for: compile again with
    // them seeded, as `tr build` does (`cmd_build::lower_to_ssa`)
    let asked = &artifacts.5.mono_ast.recompile_requests;
    if !asked.is_subset(requests) {
        let mut seeded = requests.clone();
        seeded.extend(asked.iter().cloned());
        return pipeline(run, &seeded);
    }
    if matches!(stage, Stage::Check) {
        let path = entry.map_or("-".into(), |p| p.to_string_lossy());
        for w in &warnings {
            util::print_warning(w, &path);
        }
        return ExitCode::SUCCESS;
    }
    let facts = match crate::target_cpu::host(Arm64::FACTS) {
        Ok(f) => f,
        Err(code) => return code,
    };
    // one lowering: unlike the build's driver (`front::settle_shells`), no
    // second compile with the shells the module's `shell_requests` names
    ssa_lower::lower_with_arity(&ast, &artifacts, facts).print();
    ExitCode::SUCCESS
}

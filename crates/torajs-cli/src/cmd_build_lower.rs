//! The front half of `tr build` and `tr run`: read the entry file,
//! then lex, parse, desugar, check and lower it (`torajs_unit_build::front`).

use std::process::ExitCode;

use crate::util::read_source;
use torajs_core::ssa::{Module, TargetFacts};
use torajs_link::phase_timer::PhaseTimer;
pub(crate) use torajs_unit_build::front::Front;

/// `deps`, when given, receives the files the imports resolved to
/// (the entry and builtin modules aside), as `tr watch` watches them.
pub(crate) fn lower_to_ssa(
    input: &str,
    front: &Front,
    target: TargetFacts,
    deps: Option<&mut Vec<std::path::PathBuf>>,
) -> Result<Module, ExitCode> {
    let t = PhaseTimer::start(1);
    let src = read_source(input).map_err(|e| {
        eprintln!("error: {e}");
        ExitCode::from(2)
    })?;
    torajs_unit_build::front::lower_source(input, &src, front, target, (deps, t))
}

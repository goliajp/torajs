//! Globals by target profile. A [`crate::globals_table`] name that
//! lists profiles exists only on those; every other name exists on
//! every profile.
//!
//! The namespace reads of a built-in module's source use the reserved
//! spellings (`__torajs_fs`), which the table answers as the name a
//! program spells (`fs`); a diagnostic names the program spelling.

use torajs_target::{Profile, TABLE, Target, TargetSpec};

use crate::ast::{Ast, Expr, ExprId};
use crate::modules::load_builtin::namespace_spelling;

/// The profiles `name` exists on, when that is not every profile.
fn profiles_of(name: &str) -> Option<&'static [Profile]> {
    crate::globals_table::host_profiles(name)
}

/// The target `ast` is compiled for; with none named, the host tr runs
/// on, when the table has it.
fn target(ast: &Ast) -> Option<&'static TargetSpec> {
    ast.host_target
        .or_else(|| Target::host().ok().map(Target::spec))
}

/// The profile of the target `ast` is compiled for; every host tr runs
/// on is a native one, in the table or not.
pub(crate) fn profile(ast: &Ast) -> Profile {
    target(ast).map_or(Profile::Native, |t| t.profile)
}

/// Whether a program compiled for `profile` may name the global `name`.
pub(crate) fn available(name: &str, profile: Profile) -> bool {
    profiles_of(name).is_none_or(|ps| ps.contains(&profile))
}

/// Whether the target `ast` is compiled for lacks the host global
/// `name`: [`unavailable_error`] without building the diagnostic.
pub(crate) fn unavailable(name: &str, ast: &Ast) -> bool {
    profiles_of(name).is_some_and(|ps| target(ast).is_some_and(|t| !ps.contains(&t.profile)))
}

/// The `error[host]` diagnostic for the host global `name`, read at
/// `at`, on a target whose profile lacks it: the target, where the read
/// is, the targets that have the name and how to split a program by
/// target. `None` when the name exists there.
pub(crate) fn unavailable_error(name: &str, ast: &Ast, at: ExprId) -> Option<String> {
    let profiles = profiles_of(name)?;
    let target = target(ast).filter(|t| !profiles.contains(&t.profile))?;
    Some(describe("error", name, profiles, target, ast, at))
}

/// Whether the read `at` of a host global the target lacks is in
/// JavaScript source. TypeScript refuses a name no declaration binds
/// (TS2304); in JavaScript it is an unresolvable reference, whose
/// GetValue throws a ReferenceError (§6.2.5.5), so the read compiles
/// to that throw and the diagnostic is a warning.
#[cold]
pub(crate) fn unresolvable_in_javascript(ast: &Ast, at: ExprId) -> bool {
    ast.declared_faces.in_javascript(at)
}

/// The `warning[host]` diagnostic for a read in JavaScript source that
/// [`unavailable_error`] refuses in TypeScript. Only a target whose
/// profile is not native lacks a host global.
pub(crate) fn unavailable_warning(name: &str, ast: &Ast, at: ExprId) -> Option<String> {
    if !ast
        .host_target
        .is_some_and(|t| t.profile != Profile::Native)
    {
        return None;
    }
    let profiles = profiles_of(name)?;
    let target = target(ast).filter(|t| !profiles.contains(&t.profile))?;
    (unresolvable_in_javascript(ast, at))
        .then(|| describe("warning", name, profiles, target, ast, at))
}

// only a program that fails to compile, or reads a missing host global
// from JavaScript, gets here: kept out of line so the check above stays
// small on the path every host-name read takes
#[cold]
#[inline(never)]
fn describe(
    severity: &str,
    name: &str,
    profiles: &[Profile],
    target: &TargetSpec,
    ast: &Ast,
    at: ExprId,
) -> String {
    let groups: Vec<String> = (profiles.iter())
        .map(|&p| {
            let triples: Vec<&str> = (TABLE.iter())
                .filter(|t| t.profile == p)
                .map(|t| t.triple)
                .collect();
            format!("{} ({})", triples.join(", "), p.name())
        })
        .collect();
    let mut e = format!(
        "{severity}[host]: `{}` is not available on target {} (profile {})",
        namespace_spelling(name),
        target.triple,
        target.profile.name()
    );
    if let Some(at) = location(ast, at) {
        e += &format!("\n  --> {at}");
    }
    e += &format!("\n  available on: {}", groups.join("; "));
    e += "\n  hint: split by target with package.json \"imports\":";
    e += "\n        { \"#env\": { \"node\": \"./env.native.ts\", \"default\": \"./env.portable.ts\" } }";
    e
}

/// `line:col` of the expression `at`, when it has a place in the
/// entry's source (code from another file has none); the command line
/// names the file.
fn location(ast: &Ast, at: ExprId) -> Option<String> {
    // a name carries no span of its own; the member read or the call it
    // heads starts where the name does
    let start = start_of(ast, at).or_else(|| {
        (ast.exprs.iter().enumerate()).find_map(|(i, e)| match e {
            Expr::Member { obj: x, .. }
            | Expr::Index { obj: x, .. }
            | Expr::OptChain { obj: x, .. }
            | Expr::OptIndex { obj: x, .. }
            | Expr::Call { callee: x, .. }
            | Expr::OptCall { callee: x, .. }
                if *x == at =>
            {
                start_of(ast, ExprId(i as u32))
            }
            _ => None,
        })
    })?;
    // `byte_to_line_col` answers (0, 0) for offset 0
    let (line, col) = match start {
        0 => (1, 1),
        b => ast.byte_to_line_col(b),
    };
    (line > 0).then(|| format!("{line}:{col}"))
}

/// Where the expression `e` starts, when the parser recorded its span.
fn start_of(ast: &Ast, e: ExprId) -> Option<u32> {
    (ast.expr_spans.get(e.0 as usize))
        .filter(|s| s.end > 0)
        .map(|s| s.start)
}

#[cfg(test)]
mod tests;

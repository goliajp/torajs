//! Public entry-point cluster for the type-checker — pulled out of
//! [`crate::check`] as chunk-318 of the check.rs god-file decomp.
//!
//! Six thin wrappers that all share the same shape:
//!   1. construct a `Checker`,
//!   2. run the full pipeline,
//!   3. filter / project the result into the per-caller return shape.
//!
//! Kept in their own file because callers (CLI `tr run` / `tr build`,
//! LSP `collect_diagnostics`, codegen-corpus tooling) reach them via
//! `torajs_core::check::<name>` — the re-export in `check.rs` preserves
//! that path.
//!
//! See `CheckArtifacts` for the full T-28 artifact tuple.
//!
//! Visibility: all six fns + `CheckArtifacts` are `pub` (same as before
//! the split). `Checker::new` and `Checker::run_full_pipeline` were
//! promoted from `fn` to `pub(crate) fn` to let this sibling module
//! drive them.

use crate::ast::named_prop_census::shadow_names::ShadowedNames;
use crate::ast::{Ast, ExprId};
use crate::check::{Diagnostic, GenericCallSites, Severity, Type};
use std::collections::{HashMap, HashSet};

pub(crate) mod doc_types;
mod fixpoint;
mod hidden_any;
pub(crate) mod shadowed_reads;
mod view_writes;

use fixpoint::{begin_rounds, check_to_fixpoint, fixpoint_hidden};

pub fn check(ast: &Ast) -> Result<GenericCallSites, String> {
    check_with_types(ast).map(|(g, _)| g)
}

/// T-15.g.6 (v0.5.0) — typed variant of `check`. Also returns the
/// per-Expr type map so ssa_lower can recover Promise<T>'s inner T
/// at the await Member-access site (Type::Promise is unit at SSA;
/// PromiseId interning would be the cleaner fix but threads through
/// 22+ parse_type call sites — this side-channel is the smaller
/// change).
pub fn check_with_types(ast: &Ast) -> Result<(GenericCallSites, HashMap<ExprId, Type>), String> {
    check_with_arity(ast).map(|(g, t, _, _, _, _, _)| (g, t))
}

/// T-28 — full pipeline artifacts: generic call sites, per-Expr types,
/// per-Call arity pad map, the demoted speculative-rewrite map
/// (name-based class-method rewrites whose receiver checked as a
/// builtin container; the member-call shape is restored inside the
/// mono pass — see cm_demote.rs), the contextual-any literal set, and
/// the monomorphization output (owned post-restore AST with
/// specialization FnDecls appended + call retargets + generic names
/// for lower pass-1 to skip — see check_monomorph.rs).
pub type CheckArtifacts = (
    GenericCallSites,
    HashMap<ExprId, Type>,
    HashMap<ExprId, usize>,
    HashMap<ExprId, ExprId>,
    std::collections::HashSet<ExprId>,
    crate::check_monomorph::MonoOutput,
    HashMap<String, String>,
);

/// T-28 — check that also returns the per-Call arity pad + demotion
/// maps. New callers (main.rs `tr run` / `tr build`) use this; the
/// older `check_with_types` is kept for back-compat (tests, lsp).
///
/// Runs post-check monomorphization (specializations emitted and
/// checked inference-only — RFC 20260713-mono-check-specializations)
/// after the main pipeline. A specialization's diagnostics are
/// discarded inside the pass (see check_monomorph.rs) unless the body
/// left a generic call with no retarget — that one rejects, because
/// the alternative is the lowerer panicking on the callee's name.
pub fn check_with_arity(ast: &Ast) -> Result<CheckArtifacts, String> {
    check_with_arity_warn(ast).map(|(artifacts, _)| artifacts)
}

/// RFC 20260730-undeclared-ident — variant that also surfaces
/// warnings. `tr run` / `tr build` print them to stderr without
/// rejecting — the tsc posture (diagnose + still emit). Undeclared-
/// read warnings synthesize here from the surviving mark set (one
/// per name, sorted — marks self-heal during the pipeline, so only
/// end-state marks warn); any Warning-severity diagnostics ride
/// along. Collected before the mono pass, which discards its own
/// diagnostics except where a specialization body left a hole.
///
/// A round can ask for bindings to be retyped `any`
/// ([`hidden_any::settle`], [`view_writes::settle`]).
pub fn check_with_arity_warn(ast: &Ast) -> Result<(CheckArtifacts, Vec<String>), String> {
    let (artifacts, warnings, census) = match view_writes::settle(ast) {
        Ok(round) => round,
        Err(refused) => {
            if let Some(line) = refused.census {
                eprintln!("{line}");
            }
            return Err(refused.message);
        }
    };
    if let Some(line) = census {
        eprintln!("{line}");
    }
    Ok((artifacts, warnings))
}

/// The artifacts, the warnings and the typed census line of a round,
/// unprinted: only the round that settles the program prints its line.
type Round = (CheckArtifacts, Vec<String>, Option<String>);

/// A round the check refused: its errors, and the typed census line it
/// prints when it is the program's answer. A round a later one settles
/// in its place prints nothing.
struct Refused {
    message: String,
    census: Option<String>,
}

/// One check of `ast` and its mono pass, reading the call arguments
/// `hidden` holds as values of any kind, and the members `shadowed`
/// holds as written values of another kind; with `then_open`, the
/// `then` closure proof starts open.
fn check_round(
    ast: &Ast,
    hidden: &HashSet<ExprId>,
    shadowed: &ShadowedNames,
    then_open: bool,
) -> Result<Round, Refused> {
    begin_rounds(ast);
    let mut c = fixpoint_hidden(ast, hidden, shadowed, then_open);
    // typed 覆盖率读数(`TORAJS_TYPED_CENSUS=1` 下才打)。在错误分支
    // 提前返回**之前**算 —— 一次被拒的编译同样要有读数,否则 `refused`
    // 永远是 0。见 `crate::typed_census`。
    let census = c.typed_census_line(ast);
    let error_messages: Vec<String> = c
        .errors
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    // S0 的实测闸(`crate::s0_admit`):开着时这些诊断降级成 warning,
    // 让被拒的程序照常 lower —— 于是 test262 那 366 条被拒的 case 自己
    // 就是判据 2 的探针。闸关着时这一行的唯一效果是读一次环境变量。
    let admitted = if crate::s0_admit::admit() {
        error_messages
    } else {
        if !error_messages.is_empty() {
            let missing = crate::check_assignable::class_crossing::missing_lines();
            return Err(Refused {
                message: (error_messages.into_iter().chain(missing))
                    .collect::<Vec<_>>()
                    .join("\n"),
                census,
            });
        }
        Vec::new()
    };
    let warnings = round_warnings(&c, ast, admitted);
    let before_mono = c.errors.len();
    let mut mono = crate::check_monomorph::monomorphize_and_check(&mut c, ast);
    (mono.mono_ast.generator_twin_requests).extend(std::mem::take(&mut c.twin_field_requests));
    // the census over the mono program sees the specializations' writes,
    // which no run over the generic program did: a read that would
    // answer otherwise under them asks for a round seeded with them
    let found = &mono.mono_ast.accessor_field_names.shadowed.found;
    if c.shadowed_reads.would_retype(found, &ast.class_parents) {
        let mut seed = std::mem::take(&mut c.shadowed_reads).names;
        seed.extend(found.clone());
        return check_round(ast, hidden, &seed, then_open);
    }
    // the specializations' awaits and casts, which no run over the
    // generic program typed: an await one of them types as its object
    // under a cast the proof does not clear asks for a round with the
    // proof open
    if c.proto_shadow
        .needs_typed_then_run(&mono.mono_ast, &c.expr_types)
    {
        return check_round(ast, hidden, shadowed, true);
    }
    // a void-returning value let into a slot that reads its return
    // keeps every closure's value-returning entry
    if crate::check_type_of_call_callback_subtype::void_widen::seen() {
        mono.mono_ast.void_slot_value_fns.clear();
    }
    crate::check_type_of_call::fn_slot_ret::asserted::strip(
        &mut mono.mono_ast,
        &c.fn_slot_ret.asserted_methods,
    );
    mono.mono_ast.face_slots = std::mem::take(&mut c.face_slots);
    mono.mono_ast.face_slots.ret_any = std::mem::take(&mut c.fn_slot_ret.any);
    mono.mono_ast.number_dicts = c.unions.number_dicts();
    (mono.mono_ast.contested_defaults).admit_written(std::mem::take(&mut c.own_default_undefined));
    // A specialization body's diagnostics are discarded inside the
    // pass — except when the body left a HOLE (a generic call with no
    // retarget). Those are not diagnostics about a program that
    // lowers; they say it cannot, and the lowerer's own answer to
    // them is a panic naming the callee. See
    // `check_monomorph_uninferred`.
    let mono_errors: Vec<String> = c.errors[before_mono..]
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message.clone())
        .collect();
    if !mono_errors.is_empty() {
        return Err(Refused {
            message: mono_errors.join("\n"),
            census,
        });
    }
    // a round the driver compiles again for the generator twins it
    // asked for is not the program's reading
    let census = census.filter(|_| {
        mono.mono_ast
            .generator_twin_requests
            .is_subset(&ast.generator_twin_requests)
    });
    Ok((
        (
            c.generic_call_sites,
            c.expr_types,
            c.arity_pad_count,
            c.demoted_cm_rewrites,
            c.contextual_any_literals,
            mono,
            c.global_spellings,
        ),
        warnings,
        census,
    ))
}

/// The warnings of a round: one per undeclared name read, the checker's
/// warning diagnostics, and the errors the S0 gate `admitted`.
fn round_warnings(c: &crate::check::Checker, ast: &Ast, admitted: Vec<String>) -> Vec<String> {
    // A `with` fall-through read is not a diagnostic: see
    // `Ast::with_fallthrough_idents`. The entry stays in
    // `undeclared_reads` so lowering still emits the ReferenceError
    // path for the case where the object does not carry the name.
    let mut hosted: Vec<String> = Vec::new();
    let mut undeclared: Vec<&String> = Vec::new();
    for (eid, n) in &c.undeclared_reads {
        if ast.with_fallthrough_idents.contains(eid) {
            continue;
        }
        // a host global the target lacks, read from JavaScript source
        match crate::check_type_of_ident::host_names::unavailable_warning(n, ast, *eid) {
            Some(w) => hosted.push(w),
            None => undeclared.push(n),
        }
    }
    undeclared.sort();
    undeclared.dedup();
    hosted.sort();
    hosted.dedup();
    let mut warnings: Vec<String> = undeclared
        .into_iter()
        .map(|n| format!("unknown identifier `{n}`"))
        .collect();
    warnings.extend(hosted);
    warnings.extend(
        c.errors
            .iter()
            .filter(|d| d.severity == Severity::Warning)
            .map(|d| d.message.clone()),
    );
    // 闸开时把降级掉的诊断带出来,否则一次 admit 过的编译与一次本来就
    // 干净的编译在调用方看来一模一样 —— 探针要分得清这两者。
    warnings.extend(admitted.into_iter().map(|m| format!("[s0-admit] {m}")));
    warnings
}

/// v0.3 #5 LSP — string-typed errors-only collector kept for back-
/// compat. Filters out warnings so callers that historically only
/// surfaced errors keep the same shape. New callers should prefer
/// `collect_diagnostics` (T-04).
pub fn collect_errors(ast: &Ast) -> Vec<String> {
    let c = check_to_fixpoint(ast);
    c.errors
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message)
        .collect()
}

/// T-04 (v0.3.0) — full diagnostic stream with source spans + severity.
/// LSP consumes this to publish per-site squiggles + warning bucket
/// (lint also reads this same stream once it lands in T-06).
pub fn collect_diagnostics(ast: &Ast) -> Vec<Diagnostic> {
    let c = check_to_fixpoint(ast);
    c.errors
}

/// v0.3 #5 LSP L-3 — run the full typecheck pipeline and return
/// the per-Expr type table (populated as a side-effect by every
/// `type_of` call). Caller looks up by ExprId. Errors during
/// typecheck don't abort the table — partial coverage on the
/// reachable Exprs is still useful for hover. Errors are stringified
/// (errors-only, no warnings) for back-compat with existing LSP
/// hover code; full diagnostics flow through `collect_diagnostics`.
pub fn collect_types_and_errors(ast: &Ast) -> (HashMap<ExprId, Type>, Vec<String>) {
    let c = check_to_fixpoint(ast);
    let errs: Vec<String> = c
        .errors
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.message)
        .collect();
    (c.expr_types, errs)
}

/// The per-expression types as a declaration keeps them: a union or
/// a dictionary with its members (`expr_types` holds the `any` its
/// value travels as), every other type as `expr_types` has it; a call
/// typed by its callee's declared return.
pub(crate) fn collect_decl_types(ast: &Ast) -> HashMap<ExprId, Type> {
    let c = fixpoint::check_declared(ast);
    let mut types = c.expr_types;
    types.extend(c.unions.types);
    // a call of a top-level function declared to return a union or a
    // dictionary is recorded as the `any` its value travels as
    for (eid, t) in types.iter_mut() {
        if *t == Type::Any
            && let crate::ast::Expr::Call { callee, .. } = ast.get_expr(*eid)
            && let crate::ast::Expr::Ident(f) = ast.get_expr(*callee)
            && let Some(Type::Function(_, ret)) = c.globals.get(f)
            && ret.has_lane_fold()
            && !c.generic_type_params.contains_key(f)
        {
            *t = (**ret).clone();
        }
    }
    types
}

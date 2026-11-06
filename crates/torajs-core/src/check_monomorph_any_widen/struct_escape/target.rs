//! Which functions the struct-escape lane can twin, and why.
//!
//! A `number` or `boolean` slot holds any value of its kind, so only a
//! call through `any` hands it another kind; the typed adapter would
//! then run ToNumber / ToBoolean on it, and the body would see a value
//! nobody passed (§10.2.1.3 binds the argument as it is). Such a slot
//! needs the twin only when the function's value can be called through
//! `any` at all, so a target that qualifies by scalar slots alone is
//! twinned only behind a loose value ([`Twinnable::needs_escape`]).

use crate::ast::{Ast, NameRead, Param, Stmt};
use crate::check::{Checker, Type};
use crate::check_type_ann::{resolve_type_ann_full, str_or_arr_ann, struct_shaped_ann};
use crate::check_type_to_ann::type_to_ann;
use crate::ssa_lower_parse_type::nullable_inner_boxes;

/// A target the lane can twin.
pub(in crate::check_monomorph_any_widen) struct Twinnable {
    /// The user params, past a lifted body's `__env` head.
    pub(in crate::check_monomorph_any_widen) params: Vec<Param>,
    /// Only `number` / `boolean` slots qualify it: twin it only behind
    /// a value that may be called through `any`.
    pub(in crate::check_monomorph_any_widen) needs_escape: bool,
}

/// The parameters of the top-level declaration `target`, past a lifted
/// body's `__env` head, when its body can be cloned into an all-`any`
/// twin: not generic, not a generator (an async generator's factory
/// only with its desugar-time twin), with no receiver or argv channel.
/// With `recv`, a receiver head is admitted and kept: a lifted body's
/// (`__env` then `__this`, a promoted function expression) or a
/// promoted declaration's (`__this`, reached through its receiver-first
/// shell). The boxed entry takes the receiver in argv[0], and so does
/// the twin's, so the mono adapter hands a call over as it came.
/// Answers the same before `desugar_implicit_generics` as after it: an
/// untyped parameter of a plain declaration is a type variable to be.
/// The `any`-alias devirtualization asks it too, to keep on the `any`
/// lane only calls whose target this lane will twin.
pub(crate) fn twin_clone_params(ast: &Ast, target: &str, recv: bool) -> Option<Vec<Param>> {
    clone_params(ast, target, recv, false)
}

/// [`twin_clone_params`] with a receiver head, for an object literal's
/// accessor body: one that reads `arguments` also carries its argv
/// pointer, right before `__this` (`arguments_object_objlit_argv`). The
/// twin keeps the pointer, so its adapter feeds it as the original's
/// does and the cloned body builds its arguments object from it. So
/// does [`widenable_target`] for a lifted body leading with the pointer,
/// with or without a receiver after it.
pub(crate) fn objlit_accessor_twin_params(ast: &Ast, target: &str) -> Option<Vec<Param>> {
    clone_params(ast, target, true, true)
}

fn clone_params(ast: &Ast, target: &str, recv: bool, argv_head: bool) -> Option<Vec<Param>> {
    let (params, type_params, is_generator) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            type_params,
            is_generator,
            ..
        } if name == target => Some((params, type_params, *is_generator)),
        _ => None,
    })?;
    let lifted = params.first().is_some_and(|p| p.name == "__env");
    // a class factory carrying its constructor's argv leads with the
    // pointer (`arguments_object_ctor_factory`); its twin keeps it, so
    // the twin's adapter feeds it as the factory's does
    let factory_argv = usize::from(
        target.starts_with("__new_") && params.first().is_some_and(|p| p.name == "__torajs_argv"),
    );
    let params = params[usize::from(lifted)..].to_vec();
    let implicit_generic = !lifted && params.iter().any(|p| !p.is_rest && p.type_ann.is_none());
    let argv_head = usize::from(
        argv_head && lifted && params.first().is_some_and(|p| p.name == "__torajs_argv"),
    );
    let recv_head = usize::from(
        recv && params.get(argv_head).is_some_and(|p| p.name == "__this")
            && if lifted {
                ast.fnexpr_recv_fns.contains(target)
            } else {
                ast.this_param_fns.contains(target)
            },
    );
    let plain = type_params.is_empty()
        && !implicit_generic
        && !is_generator
        && (!ast.async_generator_fns.contains(target)
            || crate::ast::minted_generator_any_twin(ast, target).is_some())
        && params[argv_head + recv_head + factory_argv..]
            .iter()
            .all(|p| {
                !matches!(
                    p.name.as_str(),
                    "__env" | "__this" | "__torajs_argv" | crate::ast::GEN_ARGV_PARAM
                ) && p.name != crate::ast::new_target_param::NEW_TARGET
            });
    plain.then_some(params)
}

/// The target `target` when this lane can twin it
/// ([`twin_clone_params`]), declaring at least one non-rest struct,
/// string, array, `number`, `boolean` or function-typed parameter. A body on the
/// hidden-argc tier counts only the parameters it may read: one it
/// never reads binds whatever the call hands it unseen.
pub(in crate::check_monomorph_any_widen) fn widenable_target(
    c: &Checker,
    ast: &Ast,
    target: &str,
    recv: bool,
) -> Option<Twinnable> {
    if c.generic_type_params.contains_key(target) {
        return None;
    }
    // a function expression reading argument values leads with its
    // argv pointer, then the receiver if it reads `this`; the twin
    // keeps both
    let params = clone_params(ast, target, recv, recv)?;
    // a receiver head admitted above is no user slot, nor is an argv
    // pointer ahead of it or a factory's
    let recv_head = (params.iter().take(2))
        .take_while(|p| p.name == "__this" || p.name == "__torajs_argv")
        .count();
    // the twin carries the hidden argc head of a length-only body
    // (`run` mirrors it), but no argv head, so a body that reads
    // argument values mints one only for the struct slots it always
    // served
    let headless = ast.headless_argv_fns.contains(target) && !target.starts_with("__new_")
        || ast.this_first_argc_fns.contains_key(target);
    let unseen = unseen_params(ast, target);
    let slots = || {
        params[recv_head..]
            .iter()
            .filter(|p| !p.is_rest && !unseen.contains(&p.name.as_str()))
    };
    let anns = || slots().filter_map(|p| p.type_ann.as_deref());
    let shaped = anns().any(|ann| {
        struct_shaped_ann(ann, &c.aliases, &c.generic_alias_decls)
            || !headless && str_or_arr_ann(ann, &c.aliases, &c.generic_alias_decls)
    });
    let scalar = !headless && anns().any(|ann| scalar_ann(c, ann));
    // a fn-typed slot calls its value through a typed entry, which not
    // every callable handed over through `any` has: the mono adapter
    // passes every such call to the twin, where the slot binds the
    // value as it is
    let fn_slot = !headless && slots().any(|p| p.type_ann.as_deref().is_some_and(fn_typed_ann));
    (shaped || scalar || fn_slot).then_some(Twinnable {
        params,
        needs_escape: !shaped,
    })
}

/// Does `ann` resolve to `number` or `boolean`?
fn scalar_ann(c: &Checker, ann: &str) -> bool {
    matches!(
        resolve_type_ann_full(ann, &c.aliases, &[], &c.generic_alias_decls),
        Some(Type::Number | Type::Boolean)
    )
}

/// Does one of `params`, past its receiver and argv heads, type a slot
/// that may not hold every value a call through `any` hands it? Only a
/// slot that travels as `any` holds whatever comes, a missing
/// argument's `undefined` among them: one annotated `any`, `unknown`
/// or a union (a union rides the any lane), a nullish `number` /
/// `boolean` ([`boxes_as_any`]), or left unannotated with no default;
/// a rest slot holds every value when its elements travel as `any`.
/// Every other slot counts.
pub(super) fn declares_lossy_slot(c: &Checker, params: &[Param]) -> bool {
    let lane = |ann: &str| resolve_type_ann_full(ann, &c.aliases, &[], &c.generic_alias_decls);
    (params.iter())
        .filter(|p| !matches!(p.name.as_str(), "__env" | "__this" | "__torajs_argv"))
        .any(|p| match (p.type_ann.as_deref(), p.is_rest) {
            (None, rest) => !rest && p.default.is_some(),
            (Some(ann), false) => !lane(ann).is_some_and(|t| boxes_as_any(&t)),
            (Some(ann), true) => !matches!(lane(ann), Some(Type::Array(e)) if *e == Type::Any),
        })
}

/// Does a slot of the resolved type `t` lower to the any box? `any`
/// does, and so does a nullish scalar, spelled out or through an
/// alias: the lowering boxes `T | null` whose `T` is
/// [`nullable_inner_boxes`], so this asks that of `T`.
fn boxes_as_any(t: &Type) -> bool {
    match t {
        Type::Any => true,
        Type::Nullable(inner, _) => nullable_inner_boxes(&type_to_ann(inner)),
        _ => false,
    }
}

/// Does `ann` type a function slot, bare pointer (`__fn(`) or closure
/// (`__cls(`), optional or not?
fn fn_typed_ann(ann: &str) -> bool {
    let t = ann.trim_start();
    let t = crate::check_type_ann::nullish_marker(t)
        .map(|(_, r)| r)
        .unwrap_or(t);
    t.starts_with("__fn(") || t.starts_with("__cls(")
}

/// The parameters a body on the hidden-argc tier that reads no
/// argument value never reads. Its materialized arguments local
/// (`__torajs_arguments`) lists them, but only its length is observed,
/// and that is the hidden argc.
fn unseen_params<'a>(ast: &'a Ast, target: &str) -> Vec<&'a str> {
    if !ast.headless_argc_fns.contains(target) || ast.headless_argv_fns.contains(target) {
        return Vec::new();
    }
    let Some((params, body)) = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name, params, body, ..
        } if name == target => Some((params, body)),
        _ => None,
    }) else {
        return Vec::new();
    };
    let stmts = body
        .iter()
        .filter(|s| !matches!(s, Stmt::LetDecl { name, .. } if name == "__torajs_arguments"));
    params
        .iter()
        .filter(|p| {
            stmts.clone().all(|s| {
                crate::ast::body_reads(ast, std::slice::from_ref(s), &p.name) == NameRead::No
            })
        })
        .map(|p| p.name.as_str())
        .collect()
}

//! The checker's run to its fixpoint: the full pipeline, run again
//! while what one run found changes how the next one types the
//! program. Moved out of [`super`].

use std::collections::HashSet;

use super::shadowed_reads::ShadowedReads;
use crate::ast::named_prop_census::shadow_names::ShadowedNames;
use crate::ast::{Ast, ExprId};
use crate::builtin_proto_shadow::ShadowSet;
use crate::check::{Checker, Severity};

/// Clear what the checker gathered over the round before: each set
/// gathers over one round of [`super::check_round`].
pub(super) fn begin_rounds(ast: &Ast) {
    crate::iface_witness::begin_round();
    crate::check_assignable::class_crossing::begin_round();
    crate::check_assignable::class_open::begin_round(!ast.class_parents.is_empty());
    crate::check_type_of_call_callback_subtype::void_widen::begin_round();
}

/// The full pipeline to its fixpoint ([`fixpoint_with`]).
///
/// A call the any-widen lane types `any` (`widen_ret_any`) is still
/// typed by its declared return in TS: `const k: number = echo(v)`
/// against `echo(s: string): string` is a type error, and the spec
/// gives it no run-time meaning. A second run types those calls by
/// the declared return; its errors are the program's. A program it
/// accepts lowers with the `any` faces, unless some position takes the
/// declared `string` but not `any` (`for (p of echo(v).split(","))`):
/// then it lowers from the declared run, as if no call were typed
/// `any`.
pub(super) fn check_to_fixpoint(ast: &Ast) -> Checker {
    fixpoint_hidden(ast, &HashSet::new(), &ShadowedNames::default(), false)
}

/// The run of [`check_to_fixpoint`] that types every call by its
/// callee's declared return, the type TS gives it, whichever run the
/// lowering would take.
pub(super) fn check_declared(ast: &Ast) -> Checker {
    fixpoint_with(ast, true, &HashSet::new(), &ShadowedNames::default(), false)
}

/// [`check_to_fixpoint`] with the call arguments `hidden` holds read as
/// values of any kind ([`super::hidden_any::settle`]), and the members
/// `shadowed` holds retyped from the first run (a round the census over
/// the mono program asked for, [`super::check_round`]); with
/// `then_open`, the first run starts with the `then` closure proof open
/// (a round the proof over the mono program asked for).
pub(super) fn fixpoint_hidden(
    ast: &Ast,
    hidden: &HashSet<ExprId>,
    shadowed: &ShadowedNames,
    then_open: bool,
) -> Checker {
    let c = fixpoint_with(ast, false, hidden, shadowed, then_open);
    if c.widen_ret_any.is_empty() {
        return c;
    }
    let declared = fixpoint_with(ast, true, hidden, shadowed, then_open);
    if has_errors(&c) || has_errors(&declared) {
        declared
    } else {
        c
    }
}

fn has_errors(c: &Checker) -> bool {
    c.errors.iter().any(|d| d.severity == Severity::Error)
}

/// The full pipeline, re-run until the cross-type widen set stops
/// growing (RFC 20260927-inferred-slot-any-widen). A binding assigned
/// an `any` value types `any` from its declaration, which changes the
/// types of every read of it — the whole table has to be recomputed
/// with the binding widened, and that can widen the next one
/// (`u = total`). The set only grows and is bounded by the program's
/// mutable `let`s. The members an any-lane write can leave holding a
/// value of another type grow the same way: their reads type `any`,
/// which can make the next write's value `any`. A grown member set no
/// read of the run would answer otherwise needs no run of its own
/// ([`ShadowedReads::would_retype`]).
///
/// The property / return slot census (`check::face_slots`) and the
/// binding and parameter census (`Checker::face_mismatch_lets` /
/// `face_mismatch_params`) are carried into the next run the same way,
/// when a read asked for one of their keys before the store that
/// entered it (`Reads::stale`): that call is typed again once the
/// census holds it. They too only grow. So do the closure captures that
/// keep a null narrow (`Narrows::capture_kept`): a closure body first
/// checked against a capture's declared `T | null` and failed, and the
/// next run types that capture at the narrow.
/// The class crossings a run notes gather over the round; a run whose
/// method calls were typed before a crossing they reach was noted is
/// run again (`class_crossing::stale`).
fn fixpoint_with(
    ast: &Ast,
    widen_ret_declared: bool,
    hidden: &HashSet<ExprId>,
    shadowed: &ShadowedNames,
    then_open: bool,
) -> Checker {
    let mut c = fresh(
        widen_ret_declared,
        hidden,
        shadowed.clone(),
        ShadowSet::then_seeded(then_open),
    );
    c.run_full_pipeline(ast);
    let program = Default::default();
    let mut held_params = 0;
    loop {
        let found = crate::let_widen::collect_cross_type_widen_inits(ast, Some(&c.expr_types));
        let shadowed = ShadowedNames::of_shared(ast, &c.expr_types, &program, c.class_shapes());
        let retypes = c.shadowed_reads.would_retype(&shadowed, &ast.class_parents);
        // a computed-key write that may give a RegExp an own `exec`
        // stands the typed String regex calls down, which only the
        // run's types can tell from an array store
        let exec = (c.proto_shadow).needs_typed_exec_run(
            ast,
            (&c.expr_types, &c.held_any.reads),
            &c.unions.types,
        );
        // an await of an object typed by a `then` closure proof that an
        // `as` cast of this run's types does not clear
        let then = c.proto_shadow.needs_typed_then_run(ast, &c.expr_types);
        let kept = &c.narrows.capture_wanted;
        // a crossing noted after a call it reaches was typed
        let crossed = crate::check_assignable::class_crossing::stale(ast, &c);
        if found.is_subset(&c.cross_type_widened)
            && !retypes
            && !c.face_slot_reads.stale
            && !exec
            && !then
            && kept.is_empty()
            && !crossed
            && c.held_any.stepped_params.len() == held_params
        {
            // no read answers otherwise under the grown set: a run
            // seeded with it would type the program the same
            c.shadowed_reads.names.extend(shadowed);
            crate::check_type_of_post_incr::refuse_unwidened(&mut c);
            c.held_any.settled_params = c.held_any.stepped_params.clone();
            return c;
        }
        held_params = c.held_any.stepped_params.len();
        let mut reads = std::mem::take(&mut c.shadowed_reads).names;
        reads.extend(shadowed);
        let mut shadow = std::mem::take(&mut c.proto_shadow);
        if exec {
            shadow.seed_exec_written();
        }
        if then {
            shadow.seed_then_open();
        }
        let next = fresh(widen_ret_declared, hidden, reads, shadow);
        c = carried(c, next, found);
        c.run_full_pipeline(ast);
    }
}

/// The run `next` seeded with what the run `c` gathered that only grows:
/// the widen set (with the inits the walk `found` over `c`'s types), the
/// slot and face census, the kept capture narrows and the stepped
/// parameters.
fn carried(mut c: Checker, mut next: Checker, found: HashSet<ExprId>) -> Checker {
    let mut seed = std::mem::take(&mut c.cross_type_widened);
    seed.extend(found);
    let mut kept = std::mem::take(&mut c.narrows.capture_kept);
    kept.extend(std::mem::take(&mut c.narrows.capture_wanted));
    next.cross_type_widened = seed;
    next.face_slots = std::mem::take(&mut c.face_slots);
    // a `const n = f` record is a read at the declaration, made again by
    // every run: one carried over would answer a call checked before the
    // declaration, or outlive the run that made it
    next.face_slots.const_fn_inits.clear();
    next.face_slots.const_fn_names.clear();
    // so are the reads of the `.then` / `.catch` handler arguments
    next.face_slots.then_bare.clear();
    next.face_slots.then_local.clear();
    next.face_slots.fn_reads.clear();
    next.face_mismatch_lets = std::mem::take(&mut c.face_mismatch_lets);
    next.face_mismatch_params = std::mem::take(&mut c.face_mismatch_params);
    next.narrows.capture_kept = kept;
    next.held_any.stepped_params = std::mem::take(&mut c.held_any.stepped_params);
    next
}

/// A checker for one run of [`fixpoint_with`]: the members `reads`
/// names read as written values of another kind, and the prototype
/// shadow state `shadow` carried from the run before.
fn fresh(
    widen_ret_declared: bool,
    hidden: &HashSet<ExprId>,
    reads: ShadowedNames,
    shadow: ShadowSet,
) -> Checker {
    let mut c = Checker::new();
    c.proto_shadow = shadow;
    c.widen_ret_declared = widen_ret_declared;
    c.hidden_any_args = hidden.clone();
    c.shadowed_reads = ShadowedReads::seeded(reads);
    c
}

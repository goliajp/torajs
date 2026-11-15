//! K.3/K.4 top-level-global and M2 fn-addr let-decl lanes of
//! [`crate::ssa_lower_stmt_let_decl`] (chunk 734 file-size split —
//! chunk 732's mutable re-repr pushed the host past the 500-line
//! hard limit unrecorded; bodies verbatim).
//!
//! - `try_lower_global_let` — main-fn binding whose name registered
//!   as a module global: GlobalRef + Store with the K.6 empty-array
//!   fast path, chunk-698 any-to-typed decode-copy, and the chunk-627
//!   ident-alias borrow-inc admission rules.
//! - `try_lower_fn_addr_let` — `let f = global_fn`: FnSig slot with
//!   FnAddr store (direct-dispatch home for immutable named-fn
//!   references).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

use crate::ssa_lower_toplevel_globals::var_seed;

mod fn_addr;
mod settle;
mod var_cell;
pub(crate) use fn_addr::try_lower_fn_addr_let;
pub(crate) use var_cell::{BindSite, emit_script_global_var_bind, global_cell_kind};

/// K.3 / K.4 — top-level data global: main fn + name in `globals` emits
/// GlobalRef + Store (K.6 empty-array fast path; refcount slots require
/// fresh-heap init). Returns false when `name` is not a module global.
pub(crate) fn try_lower_global_let(
    ctx: &mut LowerCtx,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
) -> bool {
    if global_home(ctx, name).is_none() {
        return false;
    }
    lower_global_init(ctx, name, type_ann, init)
}

/// The slot type of the data global the declaration of `name` being
/// lowered binds, `None` when it binds a local. Only a TOP-LEVEL
/// declaration of the main function is the global's own
/// (`scope_stack` holds the function frame alone there); a `let` of
/// the same name inside a block / catch / loop body is a distinct
/// binding (§14.3.1), and taking it here wrote the block's value into
/// the global slot — `var e: any = 1; { let e = "blk" } e` answered
/// "blk" (rotation 636; the `.cts` gate met it through the global-var
/// cell, which binds every top-level `var`).
pub(crate) fn global_home(ctx: &LowerCtx, name: &str) -> Option<Type> {
    if !ctx.is_main_fn || ctx.scope_stack.len() > 1 {
        return None;
    }
    ctx.globals.get(name).copied()
}

/// The store a top-level data global's initialization makes, wherever
/// it runs: at the declaration, or in a dynamic-import candidate's
/// evaluation function (`Ast::deferred_inits`).
pub(crate) fn lower_global_init(
    ctx: &mut LowerCtx,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
) -> bool {
    let Some(slot_ty) = ctx.globals.get(name).copied() else {
        return false;
    };
    let init_val = lower_global_init_val(ctx, init, slot_ty, type_ann);
    // the declaring body reads the slot as the other bodies do
    // (`var_seed::register`)
    if ctx.proofs.asserted_from_any().contains(name) && slot_ty.spells_undef_with_generic_cell() {
        ctx.undefable_heap_lets.insert(name.to_string());
    }
    // Chunk 698 — general-path mirror: an `Array<Any>` init bound
    // to a typed `Array<T>` global decode-copies into a fresh typed
    // block (the global slot takes the fresh cell's only stake, so
    // the borrow-inc below is skipped for converted inits).
    // an un-annotated assertion into a layout is cast as the same
    // annotation would cast it only over a fresh value; an array
    // something else holds keeps its cell (`var_seed::asserted_stays_boxed`)
    let asserted = (type_ann.is_none())
        .then(|| var_seed::asserted_layout_ann(ctx.ast, ctx.expr_types, init, slot_ty))
        .flatten();
    let held =
        asserted.is_some() && !crate::ssa_lower_any_cast::asserted::fresh_value(ctx.ast, init);
    let cast_ann = type_ann.map(String::as_str).or(asserted.as_deref());
    let (init_val, converted) = if held {
        (init_val, false)
    } else {
        ctx.any_init_into_slot(init, slot_ty, init_val, cast_ann)
    };
    let init_val = if converted {
        init_val
    } else {
        asserted_any_into_heap(ctx, init, slot_ty, init_val)
    };
    // RFC 20260710 C1, at the GLOBAL position — `undefined` into a
    // sentinel-capable slot binds that width's immortal cell. Without
    // it the init is an `Expr::Ident`, which the borrow gate below
    // reads as an alias of another binding and refuses for a type
    // mismatch (`const a: string | undefined = undefined` was a K.4
    // "init shape is not yet supported"); the same declaration
    // spelled `let` has worked since this rotation's second blade,
    // and the two should not disagree about one line of source.
    //
    // `converted` is the existing channel for "ownership is already
    // settled, skip the borrow gate", and a sentinel qualifies for a
    // reason the other two users do not share: the cell is immortal
    // (FLAG_STATIC_LITERAL — rc and drop are no-ops), so there is no
    // stake to settle. Answers None for Any, which boxes to
    // ANY_UNDEF through the arm below instead.
    let (init_val, converted) =
        if !converted && let Some(sentinel) = ctx.undef_value_cell(init, slot_ty) {
            (sentinel, true)
        } else {
            (init_val, converted)
        };
    // The scalar mirror of the chunk-698 crossing above, and the same
    // one the fn-scope lane has always made: an `any` init under a
    // `number` / `string` / `boolean` annotation decodes at the binding
    // boundary. Missing here, a Call-shaped init (not a borrow shape,
    // so the gate below waved it through) stored the BOX BITS into a
    // `str` global and the next read deref'd them as a Str pointer —
    // `function g(): any { return "lit" }` + `const s: string = g()`
    // was a silent SIGSEGV, while the same line spelled `let` (fn-scope
    // lane) printed `lit`. Runs after the sentinel arm: `undefined`
    // must bind the immortal cell, not ToString into "undefined".
    let (init_val, converted) = if converted {
        (init_val, converted)
    } else {
        settle::any_into_scalar(ctx, type_ann, slot_ty, init, init_val)
    };
    // Chunk 809 — an Any slot boxes a concrete init value: a
    // borrowed source rc_incs first (`box_to_any` TRANSFERS the
    // stake into the box), so the fresh box is the slot's own ref
    // and K.4's fresh-heap-init holds. Skips the borrow gate below —
    // the box already settled ownership.
    let (init_val, converted) =
        if slot_ty == Type::Any && ctx.operand_ty(&init_val) != Type::Any && !converted {
            let is_borrow = matches!(
                ctx.ast.get_expr(init),
                Expr::Ident(_) | Expr::Member { .. } | Expr::Index { .. }
            );
            (ctx.box_owned_from_expr(init, init_val, is_borrow), true)
        } else {
            (init_val, converted)
        };
    let converted = converted || settle::settle_any_read_init(ctx, init, slot_ty, &init_val);
    let init_val = if converted {
        init_val
    } else {
        settle::settle_typed_init(ctx, name, init, slot_ty, init_val)
    };
    let coerced = if slot_ty == Type::F64 && ctx.operand_ty(&init_val) == Type::I64 {
        ctx.coerce_to_f64(init_val)
    } else {
        init_val
    };
    store_init(ctx, name, slot_ty, coerced);
    true
}

/// An `any` value asserted into a single-layout heap slot (`u as
/// Map<K, V>`, `u as RegExp`) arrives as the box, whose bits are the
/// cell's pointer for a heap value; the `undefined` box takes the slot's
/// undefined cell, which a reader tests for as it does for every other
/// pointer slot. So is an array something else holds, whose box holds
/// the array's cell. An object layout is not one: its box holds a plain
/// object, cast above, or the slot holds the box itself
/// (`var_seed::asserted_stays_boxed`).
fn asserted_any_into_heap(ctx: &mut LowerCtx, init: ExprId, slot_ty: Type, v: Operand) -> Operand {
    if !matches!(ctx.ast.get_expr(init), Expr::As { .. })
        || ctx.operand_ty(&v) != Type::Any
        || !slot_ty.spells_undef_with_generic_cell()
        || matches!(slot_ty, Type::Obj(_))
    {
        return v;
    }
    crate::ssa_lower_assign_slot_fit::any_into_pointer_slot(ctx, slot_ty, v)
}

/// The store of the owned value `coerced`, of the slot's own type
/// `slot_ty`, that initializes the data global `name` at its
/// declaration. A lane that builds a declaration's value in its own way
/// (`JSON.parse` into the annotated type) binds it here when the
/// declaration is the global's: every function body reads the slot.
pub(crate) fn store_init(ctx: &mut LowerCtx, name: &str, slot_ty: Type, coerced: Operand) {
    // RFC 20260707 chunk 627 — a typed array stored into an Arr<Any>
    // global slot (T-11 widen) marks the block's elem kind for the
    // kind-aware Arr<Any> readers (621 let-decl general-path mirror;
    // self-gating no-op for non-array / Arr<Any> values).
    ctx.emit_arr_mark_kind(&coerced);
    emit_module_ns_finalize(ctx, name, slot_ty, &coerced);
    crate::ssa_lower_map_num_lane::mark_global(ctx, name, coerced);
    let ptr = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::GlobalRef(name.to_string()),
        Type::Ptr,
        None,
    );
    ctx.f.append_void(
        ctx.cur_block,
        InstKind::Store(coerced, Operand::Value(ptr), 0),
    );
    emit_script_global_var_bind(ctx, name, slot_ty, ptr, BindSite::Declaration);
}

/// A module namespace binding's object gets its §10.4.6 exotic
/// attributes from `__torajs_module_ns_finalize`, whichever slot the
/// binding lands in: the main-local lane and this global lane both
/// call here. A namespace read from a named function promotes to a
/// global, and without this the promoted object took writes
/// (`ns.count = 99` ran instead of throwing).
pub(crate) fn emit_module_ns_finalize(ctx: &mut LowerCtx, name: &str, ty: Type, val: &Operand) {
    if ty == Type::Any && ctx.ast.namespace_bindings.contains_key(name) {
        ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(ctx.intrinsics.module_ns_finalize, vec![*val]),
            Type::Void,
            None,
        );
    }
}

/// The init value of a top-level data global, by shape: the K.6
/// empty-array fast path, an `Array<Any>` literal, an ObjectLit into
/// an `any` slot (dynobj lane), or the general expression — the head
/// of [`try_lower_global_let`], split at the function cap (rotation
/// 636); body verbatim.
fn lower_global_init_val(
    ctx: &mut LowerCtx,
    init: ExprId,
    slot_ty: Type,
    type_ann: Option<&String>,
) -> Operand {
    if let Expr::Array(els) = ctx.ast.get_expr(init)
        && els.is_empty()
        && matches!(slot_ty, Type::Arr(_))
    {
        let alloc_fn = if let Type::Arr(arr_id) = slot_ty
            && ctx.arr_layouts[arr_id.0 as usize] == Type::Any
        {
            ctx.intrinsics.arr_alloc_any
        } else {
            ctx.intrinsics.arr_alloc
        };
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(alloc_fn, vec![Operand::ConstI64(0)]),
            slot_ty,
            None,
        );
        Operand::Value(v)
    } else if let Expr::Array(els) = ctx.ast.get_expr(init)
        && let Type::Arr(arr_id) = slot_ty
        && ctx.arr_layouts[arr_id.0 as usize] == Type::Any
    {
        let ids: Vec<ExprId> = els.clone();
        ctx.lower_array_any_literal(&ids)
    } else if slot_ty == Type::Any && matches!(ctx.ast.get_expr(init), Expr::ObjectLit { .. }) {
        // Rotation 204 — mirror of the fn-scope P3.2 arm
        // (`lower_let_init_val`): an ObjectLit init in an Any slot
        // lowers through the dynobj lane, NOT the anon-struct lane —
        // the define/expando write-back contract requires a dynobj
        // cell. The raw Ptr result rides the chunk-809 box station
        // below (Ptr is not refcounted at the SSA level, so no
        // borrow-inc fires; the fresh dynobj's +1 transfers into the
        // tag-4 box and K.4's fresh-heap-init holds).
        ctx.lower_dynobj_init(init)
    } else {
        // Chunk 780 — pin the declared struct layout for a direct
        // ObjectLit init (global-lane mirror of the fn-scope hint;
        // see `let_declared_obj_layout` field doc). Consumed by
        // `resolve_objlit_layout` via take-once.
        let site = crate::check_assignable::lit_pin::LitSite::LetAnnotated;
        ctx.pin_declared(site, slot_ty, type_ann.map(String::as_str), init);
        ctx.lower_expr(init)
    }
}

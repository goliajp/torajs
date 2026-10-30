//! `recv[key](args…)` where the receiver types as `any` — the
//! index-call receiver-semantics arm (RFC 20260728-gen-forof-
//! yieldstar F0b).
//!
//! ES §13.3.6.2 EvaluateCall: a property-reference callee makes
//! this a METHOD call — thisValue is the base. Before this arm the
//! Index callee (typing Any) fell into the bare any-call layer,
//! which read the property as a value and called it receiverless:
//! a builtin reified cell hit its this-undefined TypeError and a
//! user objlit method ran with `this` undefined.
//!
//! The lowering mirrors the named-form sibling
//! ([`crate::ssa_lower_any_method_call`]): receiver boxes at the
//! any-lane boundary, the key boxes to an Any the runtime
//! ToPropertyKey-dispatches (Str/short-str name → by-name dispatch,
//! Symbol → symbol face, everything else → ToString), args pack via
//! the shared `pack_any_argv` ledger, and an Ident receiver's
//! variable slot rides along for growth-relocating methods.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_any_method_call::{emit_any_method_call, pack_any_argv};

/// True when the index expression is a symbol key — the syntactic
/// `Symbol.<wellKnown>` member read, or anything the checker typed
/// `Symbol` (a symbol-valued binding).
fn index_is_symbol_key(ctx: &LowerCtx<'_>, index: ExprId) -> bool {
    if let Expr::Member { obj, .. } = ctx.ast.get_expr(index)
        && let Expr::Ident(n) = ctx.ast.get_expr(*obj)
        && n == "Symbol"
    {
        return true;
    }
    matches!(ctx.expr_types.get(&index), Some(crate::check::Type::Symbol))
}

/// The element read's REPRESENTATION is `any` even though the
/// checker named a sharper type — the doctrine
/// [`crate::ssa_lower_any_call::callee_slot_is_any`] states for a
/// bare Ident callee, one shape further out.
///
/// A top-level binding promoted for named-fn visibility takes the
/// slot type K.3b inferred, and for an array of closures that is
/// `any[]`: the elements are boxes. The checker's MAIN-side view of
/// the same binding is still the array literal's own element type,
/// so `arr[0]` types as a Function while the value the call has to
/// work with is an Any. The typed indirect lane does not claim it
/// and the call fell through to "unsupported callee form: Index" —
/// a hard reject on `const arr = [(a: number) => a]` the moment any
/// named fn read `arr`, while the identical program spelled
/// `const arr: any[] = […]` worked (there the annotation makes both
/// homes agree).
///
/// Reading the SLOT rather than the checker answers it: `locals`
/// first, so a binding shadowed inside a fn body is not mistaken
/// for the global of the same name. A keyed hop off such a slot is
/// itself an Any value, and indexing an Any answers Any, so the
/// question recurses down the chain to the binding it starts from.
pub(crate) fn obj_slot_elems_are_any(ctx: &LowerCtx<'_>, obj: ExprId) -> bool {
    let slot_is_any = |ty: &Type| match ty {
        Type::Any => true,
        Type::Arr(aid) => ctx.arr_layouts[aid.0 as usize] == Type::Any,
        _ => false,
    };
    match ctx.ast.get_expr(obj) {
        Expr::Ident(n) => match ctx.locals.get(n) {
            Some(l) => slot_is_any(&l.ty),
            None => ctx.globals.get(n).is_some_and(slot_is_any),
        },
        Expr::Index { obj: inner, .. } => obj_slot_elems_are_any(ctx, *inner),
        // The literal itself, called through (`[d.n][0](2)`): the
        // same gate that sends it down the any lane answers here.
        Expr::Array(els) => {
            let has_spread = els
                .iter()
                .any(|e| matches!(ctx.ast.get_expr(*e), Expr::Spread { .. }));
            crate::ssa_lower_array_any_gate::takes_any_lane(ctx, els, obj, has_spread)
        }
        _ => false,
    }
}

/// A struct / class receiver keyed by a compile-time literal, which
/// `check_type_of_index` already resolves through the member checker
/// on the READ side (`g[0]` ≡ `g."0"` per §7.1.19 ToPropertyKey).
/// The call side had no matching arm: `class C { [1]() {} }` let
/// `c[1]` answer a function and `c[1]()` crash the compiler with
/// "unsupported callee form: Index", while `(c as any)[1]()` ran —
/// the receiver's own spelling deciding whether the program compiles.
///
/// Only keys the string-literal fold in `parse_postfix_index`
/// declines reach here: an IdentifierName key was rewritten to a
/// `Member` at parse time and never takes this shape. So the lane
/// picks up exactly the numeric and non-identifier spellings, and
/// pays the any-lane boxing on a shape that until now paid a panic.
fn struct_recv_literal_key(ctx: &LowerCtx<'_>, obj: ExprId, index: ExprId) -> bool {
    matches!(
        ctx.expr_types.get(&obj),
        Some(crate::check::Type::Struct(_) | crate::check::Type::ClassRef(_))
    ) && crate::ast::literal_prop_key(ctx.ast, index)
        .as_ref()
        .and_then(|k| k.as_str())
        .is_some()
}

/// Try to lower `callee(args…)` as an any-receiver index-keyed
/// method call. Returns `None` unless the callee is an Index read
/// off an `any`-typed object.
pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    // Rotation 591 — §13.3.6.2 reads the base off the REFERENCE, and
    // a type assertion does not consume one: `(a[0] as any)()` calls
    // with `this === a` exactly as `a[0]()` does. The shape test
    // peels `As`; every TYPE test below keeps the unpeeled `callee`.
    let shape = ctx.peel_as_wrappers(callee);
    let Expr::Index { obj, index } = ctx.ast.get_expr(shape) else {
        return None;
    };
    let (obj, index) = (*obj, *index);
    // A symbol-keyed index call rides this lane for TYPED receivers
    // too (`[1][Symbol.iterator]()`, `set[Symbol.iterator]()`) — the
    // receiver boxes at the boundary below and the runtime's symbol
    // face dispatches with the receiver in place.
    //
    // Rotation 591 — so does an element read that ALREADY dispatches
    // dynamically (`c: any[]` → `c[0]()`, or any `as any` spelling):
    // the callee's own type is Any, so the alternative is the bare
    // any-call layer, which drops the base outright. Routing it here
    // costs nothing it was not already paying and restores the
    // receiver. A callee typing as a concrete Function is deliberately
    // NOT admitted: `ops[i](x)` keeps its typed CallIndirect, and its
    // receiver is the separate ABI question the typed lane owns.
    // A type asserted on the element read (`(fs[0] as F)()`) is
    // admitted too: the assertion says nothing about the function the
    // element holds, and only this lane keeps the receiver.
    let callee_dispatches_dynamically =
        matches!(ctx.expr_types.get(&callee), Some(crate::check::Type::Any))
            || ctx.asserts_type(callee);
    if !matches!(ctx.expr_types.get(&obj), Some(crate::check::Type::Any))
        && !index_is_symbol_key(ctx, index)
        && !callee_dispatches_dynamically
        && !obj_slot_elems_are_any(ctx, obj)
        && !struct_recv_literal_key(ctx, obj, index)
    {
        return None;
    }

    let recv = ctx.lower_expr(obj);
    // An `xs as any` receiver reaches here as a typed SSA value (the
    // As cast is a pass-through for heap values) — box at this
    // any-lane boundary; already-Any receivers pass through
    // (borrow-shaped, the runtime only borrows).
    let recv = if matches!(ctx.operand_ty(&recv), Type::Any) {
        recv
    } else {
        ctx.box_to_any(recv)
    };
    // Rotation 550 — an owned receiver is live across the key's and
    // every argument's lower; park it for their throw paths (the
    // named-form arm's account).
    let recv_tok = ctx.park_owned_temp(obj, &recv);
    // Ident receivers ride their variable slot along so
    // growth-relocating methods (push) write the fresh block pointer
    // back — same two shapes as the named-form arm.
    let recv_slot = if let Expr::Ident(n) = ctx.ast.get_expr(obj) {
        if let Some(info) = ctx.locals.get(n) {
            Operand::Value(info.slot)
        } else if ctx.globals.contains_key(n) {
            let name = n.clone();
            let gref = ctx
                .f
                .append_inst(ctx.cur_block, InstKind::GlobalRef(name), Type::Ptr, None);
            Operand::Value(gref)
        } else {
            Operand::ConstPtrNull
        }
    } else {
        Operand::ConstPtrNull
    };

    // The key boxes to an Any the runtime dispatches on. Ledger per
    // the chunk-496 three-shape rule: a borrowed refcounted operand
    // rc-incs before the TRANSFER-shaped box, temps hand their
    // reference to the box, already-Any keys pass through borrowed.
    let key_raw = ctx.lower_expr(index);
    let key_ty = ctx.operand_ty(&key_raw);
    // Who owns the key is `expr_is_fresh_owned`'s question, not a
    // second roster's: a roster of AST shapes cannot read through a
    // cast, and `k as any` is a cast around an Ident (rotation 572 —
    // the argv packer's copy of this roster freed a binding's only
    // stake that way). Regex is this family's one documented
    // difference: `lower_expr` hands back the LICM-cached cell.
    let key_is_borrow = !ctx.expr_is_fresh_owned(index)
        || matches!(
            ctx.ast.get_expr(ctx.peel_as_wrappers(index)),
            Expr::Regex { .. }
        );
    let (key, key_boxed) = if key_ty == Type::Any {
        (key_raw, false)
    } else {
        (ctx.box_owned_from_expr(index, key_raw, key_is_borrow), true)
    };
    // The key is ours too (a box we minted, or an owned already-Any
    // temp the release below covers) — park it across the args.
    let key_tok = if key_boxed {
        Some(ctx.push_throw_temp(key, Type::Any))
    } else {
        ctx.park_owned_temp(index, &key)
    };

    let packed = pack_any_argv(ctx, args);
    let argv = packed.argv;

    let result = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.any_index_method_call,
            vec![
                recv,
                key,
                recv_slot,
                Operand::Value(argv),
                Operand::ConstI64(args.len() as i64),
            ],
        ),
        Type::Any,
        None,
    );
    // Release the boxes' references BEFORE the throw check — the
    // runtime borrowed argv and the key; per-method glue inc'd
    // whatever it stored.
    packed.release(ctx);
    ctx.unpark_owned_temp(key_tok);
    ctx.unpark_owned_temp(recv_tok);
    if key_boxed {
        ctx.emit_drop_value(key, Type::Any);
    } else {
        // An already-Any key minted by a Call is an owned temp the
        // runtime only borrowed (borrow shapes self-gate false).
        ctx.release_owned_temp(index, &key);
    }
    // A Call-shaped receiver is an owned Any temp the runtime only
    // borrowed — mirrors the named-form arm's receiver account.
    ctx.release_owned_temp(obj, &recv);
    // The result is an OWNED Any already in hand — the throw path
    // must release it.
    ctx.emit_throw_check_owned(None, Operand::Value(result), Type::Any);
    Some(Operand::Value(result))
}

/// A struct field typed `Function` whose slot holds an Any — a class
/// method read as a value stored in an object literal (`{ f: d.n }`;
/// S2.34 hands out the prototype's cell boxed, so the field is an Any
/// slot whatever the checker calls it). The typed field arms of
/// `ssa_lower_call_struct_method_dispatch` cannot call through it; the
/// runtime's struct arm resolves the field by key and calls with the
/// object as `this` (§13.3.6.2) — the same any method call the
/// index-keyed lane above rides.
pub(crate) fn emit_any_field_call(
    ctx: &mut LowerCtx<'_>,
    obj: ExprId,
    recv_op: Operand,
    name: &str,
    args: &[ExprId],
) -> Operand {
    let recv_tok = ctx.park_owned_temp(obj, &recv_op);
    let boxed = ctx.box_to_any(recv_op);
    let result = emit_any_method_call(ctx, boxed, name, Operand::ConstPtrNull, args);
    ctx.unpark_owned_temp(recv_tok);
    ctx.release_owned_temp(obj, &recv_op);
    ctx.emit_throw_check_owned(None, Operand::Value(result), Type::Any);
    Operand::Value(result)
}

//! `f.caller` / `f.arguments` on a function that owns neither.
//!
//! §10.2.4 AddRestrictedFunctionProperties installs the two names on
//! %Function.prototype% only, as accessors whose getter and setter are
//! %ThrowTypeError%. A strict function, a generator and an async
//! function get no own entry (§17.1 forbids an implementation from
//! adding one), so §10.1.8.1 OrdinaryGet and §10.1.9.2 OrdinarySet both
//! land on the thrower — unless the program changed one of the links:
//! an own property defined on the function, its [[Prototype]] replaced,
//! or the accessor on %Function.prototype% redefined or deleted.
//!
//! When the receiver is a top-level declaration of one of those kinds
//! and the whole program provably changes none of the links, the
//! outcome is known while compiling and the throw is emitted directly.
//! Otherwise the access boxes the function object and takes the `any`
//! member lane, which walks the real chain. A sloppy ordinary function
//! keeps the own-property lanes: the legacy own entries are an allowed
//! extension.
//!
//! Only a read or write whose key is literally `caller` / `arguments`
//! reaches the declaration walk, and the whole-program scan runs once,
//! on the first such access, so a program without one pays nothing.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

const MSG: &str = "'caller', 'callee', and 'arguments' properties may not be accessed";

const TAG_UNDEF: i64 = torajs_abi::AnySlotTag::Undef as i64;

/// How an access to a restricted function's `caller` / `arguments`
/// lowers.
enum Route {
    /// Nothing in the program can change the answer: the inherited
    /// %ThrowTypeError% runs.
    Throw,
    /// The program may have changed the chain: ask it at run time.
    AnyLane,
}

/// The route for `obj.<key>` when `obj` names a top-level function
/// declaration that owns no `caller` / `arguments`. Resolves the name
/// the way an identifier read does (`ssa_lower_ident::lower`).
fn route(ctx: &LowerCtx<'_>, obj: ExprId, key: &str) -> Option<Route> {
    if key != "caller" && key != "arguments" {
        return None;
    }
    let Expr::Ident(n) = ctx.ast.get_expr(obj) else {
        return None;
    };
    if ctx.locals.contains_key(n) || ctx.scans.proto_shadow.writes_global(n) {
        return None;
    }
    let resolved = ctx.call_retargets.get(&obj).unwrap_or(n);
    if !ctx.fn_table.contains_key(resolved) {
        return None;
    }
    let ast = ctx.ast;
    if !owns_no_restricted_props(ast, n) {
        return None;
    }
    let escapes = ctx
        .scans
        .fn_value_escapes
        .get_or_init(|| value_escapes(ast));
    if escapes.contains(n) || ctx.scans.proto_shadow.reaches_function_proto(key) {
        return Some(Route::AnyLane);
    }
    Some(Route::Throw)
}

/// Whether the top-level function declaration `n` is one §10.2.4
/// gives no own `caller` / `arguments`: strict, a generator or async.
/// The last declaration of a name is the one the binding holds.
pub(crate) fn owns_no_restricted_props(ast: &Ast, n: &str) -> bool {
    let Some(body) = ast.stmts.iter().rev().find_map(|s| match s {
        Stmt::FnDecl { name, body, .. } if name == n => Some(body),
        _ => None,
    }) else {
        return false;
    };
    ast.generator_factory_classes.contains_key(n)
        || ast.async_fns.contains(n)
        || ast.async_generator_fns.contains(n)
        || !ast.body_is_sloppy(body)
}

/// Every identifier whose occurrence is not one of the positions that
/// only call or read through the function: a call's callee, the base
/// of a named member access other than `__proto__`, a `typeof`
/// operand. Anything else — an argument (`Object.defineProperty(f,
/// …)`), an initializer, a cast, a `__proto__` write — lets some other
/// code reach the function object. Any `__proto__` access or
/// `new.target` in the module counts every name as escaping: either
/// reaches %Function.prototype% (or a generator's prototype) through
/// some other function's value. Scope-blind: a local spelled the same
/// only costs the run-time lane.
fn value_escapes(ast: &Ast) -> HashSet<String> {
    let mut contained: HashSet<ExprId> = HashSet::new();
    let mut reaches_proto = false;
    for e in &ast.exprs {
        match e {
            Expr::Member { name, .. } | Expr::OptChain { name, .. } if name == "__proto__" => {
                reaches_proto = true;
            }
            Expr::NewTarget => reaches_proto = true,
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                contained.insert(*callee);
            }
            Expr::Member { obj, name } | Expr::OptChain { obj, name } if name != "__proto__" => {
                contained.insert(*obj);
            }
            Expr::TypeOf { expr } => {
                contained.insert(*expr);
            }
            _ => {}
        }
    }
    let mut out = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Ident(n) = e
            && (reaches_proto || !contained.contains(&ExprId(i as u32)))
        {
            out.insert(n.clone());
        }
    }
    out
}

fn emit_throw(ctx: &mut LowerCtx<'_>) {
    let msg = ctx.intern_string_literal(MSG);
    let raiser = ctx.intrinsics.throw_type_error_str;
    let cur_block = ctx.cur_block;
    ctx.f
        .append_void(cur_block, InstKind::Call(raiser, vec![Operand::Value(msg)]));
    ctx.emit_throw_check(None);
}

/// The value a thrown-past read leaves behind: never read, shaped as
/// the `any` the own-property lane answers.
fn dead_any(ctx: &mut LowerCtx<'_>) -> Operand {
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BoxAny(TAG_UNDEF, Operand::ConstI64(0)),
        Type::Any,
        None,
    );
    Operand::Value(v)
}

/// `f.caller` on a function-typed receiver `obj` already lowered to
/// `obj_val`.
pub(crate) fn try_lower_read(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    obj: ExprId,
    obj_val: Operand,
    key: &str,
) -> Option<Operand> {
    match route(ctx, obj, key)? {
        Route::Throw => {
            emit_throw(ctx);
            Some(dead_any(ctx))
        }
        Route::AnyLane => {
            let boxed = ctx.box_to_any_from_expr(obj, obj_val);
            Some(crate::ssa_lower_any_member::lower_any_member_read(
                ctx, eid, boxed, key,
            ))
        }
    }
}

/// `f.caller = v` on a function-typed receiver. §13.15.2 evaluates the
/// right-hand side before PutValue reaches the setter. On the throw
/// route an owned right-hand temp is released before the throw; what
/// follows it is unreachable and only keeps the own-property lane's
/// value shape.
pub(crate) fn try_lower_write(
    ctx: &mut LowerCtx<'_>,
    eid: ExprId,
    (obj, obj_val): (ExprId, Operand),
    key: &str,
    value: ExprId,
) -> Option<Operand> {
    if let Route::AnyLane = route(ctx, obj, key)? {
        let boxed = ctx.box_to_any_from_expr(obj, obj_val);
        return Some(crate::ssa_lower_assign_member_any::lower_dynobj_assign(
            ctx, eid, boxed, key, value, &None, false,
        ));
    }
    let v = ctx.lower_expr(value);
    let transfers = ctx.expr_transfers_ownership(value);
    let v_ty = ctx.operand_ty(&v);
    if transfers {
        ctx.release_owned_temp(value, &v);
    }
    emit_throw(ctx);
    Some(crate::ssa_lower_assign_member::finish_assign_value(
        ctx, eid, v, v_ty, transfers,
    ))
}

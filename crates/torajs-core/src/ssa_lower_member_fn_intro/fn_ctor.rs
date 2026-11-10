//! The reflection a function reaches through its kind: its
//! `constructor` and its [[Prototype]].
//!
//! The function's kind fixes which constructor §10.2's [[Prototype]]
//! chain reaches: %Function% (§20.2.3.1), %AsyncFunction% (§27.7.3.1),
//! %GeneratorFunction% (§27.3.3.1) or %AsyncGeneratorFunction%
//! (§27.4.3.1). A top-level declaration says which while compiling, so
//! a read through its bare value needs no function object: the kind's
//! constructor is read beside one kernel call, which answers an own
//! `constructor` entry from the function's props bag first and that
//! constructor otherwise (%Function% the kernel's own answer, so a
//! plain function's read calls no constructor-value entry). A closure
//! value's kind is in its cell header, read at run time.
//!
//! Only a program that spells a `constructor` member declares the
//! kernel and the two non-plain constructor reads, and only one that
//! spells `getPrototypeOf` declares %AsyncFunction.prototype%'s read;
//! each is linked only where a read calls it.

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::id_hash::HashMap;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// torajs-meta `fnkind_ctor.rs` — `(fn_ptr, key, fallback) -> any`,
/// borrowed; a `fallback` of 0 answers %Function%.
const FN_CTOR: &str = "__torajs_fnprops_ctor_value";
/// torajs-dispatch seams — %GeneratorFunction% /
/// %AsyncGeneratorFunction% (kind 0 / 1) and %AsyncFunction%.
const GENFN_CTOR: &str = "__torajs_genfn_ctor";
const ASYNCFN_CTOR: &str = "__torajs_asyncfn_ctor";
/// torajs-dispatch seam — %AsyncFunction.prototype%, owned.
const ASYNCFN_PROTO: &str = "__torajs_asyncfn_proto";

/// Declare the kernel and the constructor reads when some member read
/// spells `constructor`, and the async prototype read when one spells
/// `getPrototypeOf`.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>, ast: &Ast) {
    let spells = |n: &str| {
        ast.exprs
            .iter()
            .any(|e| matches!(e, Expr::Member { name, .. } if name == n))
    };
    use crate::ssa_lower_synthesize_main::declare_intrinsic;
    if spells("constructor") {
        let params = [Type::Ptr, Type::Ptr, Type::Any];
        declare_intrinsic(module, fn_table, FN_CTOR, &params, Type::Any);
        declare_intrinsic(module, fn_table, GENFN_CTOR, &[Type::I64], Type::Any);
        declare_intrinsic(module, fn_table, ASYNCFN_CTOR, &[], Type::Any);
    }
    if spells("getPrototypeOf") {
        declare_intrinsic(module, fn_table, ASYNCFN_PROTO, &[], Type::Any);
    }
}

/// The kind the constructor read keys on: 0 plain, 1 async, 2
/// generator, 3 async generator.
fn flavor(ast: &Ast, n: &str) -> i64 {
    if ast.generator_factory_classes.contains_key(n) {
        2 + i64::from(ast.async_generator_fns.contains(n))
    } else {
        i64::from(ast.async_fns.contains(n))
    }
}

/// `obj.constructor` on a function-typed receiver; `None` leaves every
/// other read to the caller's fall-through.
pub(crate) fn try_lower_read(
    ctx: &mut LowerCtx<'_>,
    obj: ExprId,
    obj_val: Operand,
    obj_ty: &Type,
    name: &str,
) -> Option<Operand> {
    if name != "constructor" {
        return None;
    }
    // RFC 20260721 刀 4 — a Closure-typed receiver: keyed at run time
    // on the cell's kind bits (an own expando shadows inside the
    // kernel). The constructors are immortal, the box is rc-free.
    if matches!(obj_ty, Type::Closure(_)) {
        let cur_block = ctx.cur_block;
        let v = ctx.f.append_inst(
            cur_block,
            InstKind::Call(ctx.intrinsics.closure_ctor_value, vec![obj_val]),
            Type::Any,
            None,
        );
        return Some(Operand::Value(v));
    }
    if !matches!(obj_ty, Type::FnSig(_)) {
        return None;
    }
    // a top-level declaration, resolved the way an identifier read is
    let Expr::Ident(n) = ctx.ast.get_expr(obj) else {
        return None;
    };
    if ctx.locals.contains_key(n) {
        return None;
    }
    let resolved = ctx.call_retargets.get(&obj).unwrap_or(n);
    if !ctx.fn_table.contains_key(resolved) {
        return None;
    }
    let fid = *ctx.fn_table.get(FN_CTOR)?;
    let fallback = match flavor(ctx.ast, resolved).max(flavor(ctx.ast, n)) {
        0 => Operand::ConstI64(0),
        k => {
            let (read, args) = if k == 1 {
                (*ctx.fn_table.get(ASYNCFN_CTOR)?, Vec::new())
            } else {
                let kind = Operand::ConstI64(k - 2);
                (*ctx.fn_table.get(GENFN_CTOR)?, vec![kind])
            };
            // the constructors are immortal: the read's +1 needs no release
            let call = InstKind::Call(read, args);
            Operand::Value(ctx.f.append_inst(ctx.cur_block, call, Type::Any, None))
        }
    };
    let key_str = ctx.intern_string_literal(name);
    let args = vec![obj_val, Operand::Value(key_str), fallback];
    let v = ctx
        .f
        .append_inst(ctx.cur_block, InstKind::Call(fid, args), Type::Any, None);
    Some(Operand::Value(v))
}

/// `Object.getPrototypeOf(arg)` when `arg` names a top-level function
/// (or a generator factory) that no local binding shadows; `None`
/// leaves every other receiver to the runtime classifier.
pub(crate) fn proto_of_decl(ctx: &mut LowerCtx<'_>, arg: ExprId) -> Option<Operand> {
    let Expr::Ident(fn_name) = ctx.ast.get_expr(arg) else {
        return None;
    };
    // a local of the same name is the value read, not the declaration
    if ctx.locals.contains_key(fn_name) {
        return None;
    }
    // RFC 20260713 blade 5 cut 4 — a generator factory fn as the
    // receiver: `Object.getPrototypeOf(g)` answers the
    // %GeneratorFunction.prototype% / %AsyncGeneratorFunction
    // .prototype% intrinsic singleton per §27.3 (compile-time
    // resolved from the factory name; the fn value itself is never
    // materialized).
    if ctx.ast.generator_factory_classes.contains_key(fn_name) {
        let kind: i64 = if ctx.ast.async_generator_fns.contains(fn_name) {
            1
        } else {
            0
        };
        let v = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::Call(ctx.intrinsics.genfn_proto, vec![Operand::ConstI64(kind)]),
            Type::Any,
            None,
        );
        return Some(Operand::Value(v));
    }
    if !ctx.fn_table.contains_key(fn_name) {
        return None;
    }
    // An async decl's is %AsyncFunction.prototype% (§27.7.3), owned.
    if ctx.ast.async_fns.contains(fn_name)
        && let Some(&read) = ctx.fn_table.get(ASYNCFN_PROTO)
    {
        let call = InstKind::Call(read, Vec::new());
        let v = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
        return Some(Operand::Value(v));
    }
    // Ordinary top-level fn receiver — §10.2 a function's
    // [[Prototype]] is %Function.prototype% (builtin-proto tag 13),
    // mirroring the runtime classifier's Tag::Closure answer. Bare
    // fn idents lower to non-refcounted FnSig operands, which used
    // to fall through to the null arm.
    let proto = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::Call(
            ctx.intrinsics.get_builtin_prototype,
            vec![Operand::ConstI64(13)],
        ),
        Type::Ptr,
        None,
    );
    // Owned box off the borrowed singleton slot — the consumer's
    // drop balances (see any_boxed_builtin_proto's twin note).
    ctx.emit_rc_inc(Operand::Value(proto));
    let v = ctx.f.append_inst(
        ctx.cur_block,
        InstKind::BoxAny(4, Operand::Value(proto)),
        Type::Any,
        None,
    );
    Some(Operand::Value(v))
}

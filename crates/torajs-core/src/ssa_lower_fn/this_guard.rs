//! A method body's `this` read in its own layout.
//!
//! A generic instance view (`ssa_lower_pass_0_5::generic_views`) reads
//! the fields it may hold laid out otherwise by name, and `this` is a
//! view too: the body of `Box<number>`'s method is entered with
//! whatever instance the call's receiver holds, and a call through a
//! `Box<number>` binding holding a `Box<any>` instance reaches it with
//! a boxed value where the body reads a float. Reading every `this`
//! field of such a body by name would put the any lane in its loops,
//! so the body checks the instance once, on entry: an instance of a
//! row laid out otherwise is called again by name, which finds the
//! body of the instance's own class, and every other instance runs the
//! body with `this` read typed.
//!
//! A constructor's `this` is the instance its own factory or a
//! subclass's `super(...)` allocated, laid out as the class at least,
//! so it needs no check.
//!
//! Only a plain method takes the check: the by-name call that answers
//! for it hands the body's parameters over boxed and brings back a
//! number, boolean, string or `any` answer (`by_name::answer`). An
//! accessor, a generator or async body, a method with a mangled or
//! internal name, a parameter that may carry an `undefined` sentinel,
//! a rest parameter, a parameter with no box of its own (a bare
//! function value), a return narrowed to an integer, and a body some
//! row laid out otherwise also runs as its own (no check could send it
//! elsewhere) keep `this` a view.

use crate::ast;
use crate::ssa::{BinOp, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_call_vtable_dispatch::by_name;

/// Set the body's `this` up to be read typed, emitting the entry check
/// when some row it may be entered with is laid out otherwise.
pub(super) fn enter(ctx: &mut LowerCtx<'_>, name: &str, params: &[ast::Param]) {
    let Some(tail) = name.strip_prefix("__cm_") else {
        return;
    };
    if ctx.proofs.views().none() {
        return;
    }
    let base = tail.split_once("$$").map_or(tail, |(b, _)| b);
    let ctor = base.strip_suffix("__ctor");
    if ctor.is_some_and(|c| ctx.ast.class_parents.contains_key(c)) {
        ctx.proofs.this_exact = true;
        return;
    }
    let ann = params.first().filter(|p| p.name == "__this");
    let Some(view) = ann.and_then(|p| p.type_ann.as_deref()) else {
        return;
    };
    if !ctx.laid_views().fields.contains_key(view) {
        return;
    }
    let Some(m) = plain_method(ctx, name, params) else {
        return;
    };
    let Some(foreign) = foreign_tags(ctx, (name, view), &m) else {
        return;
    };
    if !foreign.is_empty() {
        emit_check(ctx, &m, &foreign);
    }
    ctx.proofs.this_exact = true;
}

/// The method `name` is the body of, when the by-name call can stand
/// in for entering it.
fn plain_method(ctx: &LowerCtx<'_>, name: &str, params: &[ast::Param]) -> Option<String> {
    let base = name.split_once("$$").map_or(name, |(b, _)| b);
    let ast = ctx.ast;
    // the longest class name the body's name starts with, since a
    // class name may itself hold `__`
    let class = (ast.class_parents.keys())
        .filter(|c| base.starts_with(&format!("__cm_{c}__")))
        .max_by_key(|c| c.len())?;
    let m = base[format!("__cm_{class}__").len()..].to_string();
    let accessor = (ast.accessor_getters.values())
        .chain(ast.accessor_setters.values())
        .any(|f| f == base);
    // an integer-narrowed return would cut a fraction the instance's
    // own body answers
    let ret_ok = matches!(
        ctx.f.ret,
        Type::Void | Type::Any | Type::F64 | Type::Bool | Type::Str
    ) && !ctx.ret_ann_nullable();
    // a rest parameter arrives packed, and the by-name call would
    // hand the packed array over as one argument
    let undef_param = params.iter().skip(1).any(|p| {
        (p.type_ann.as_deref()).is_some_and(|a| crate::check_type_ann::is_nullish_marker(a))
            || ctx.num_f64_slots.param_takes_undef_sentinel(name, &p.name)
            || p.default.is_some()
            || p.is_rest
    });
    // the by-name call boxes every parameter as it is, and a bare
    // function value or an inline struct has no box of its own
    let boxed_ok = (ctx.f.params.iter().skip(1)).all(|p| {
        let ty = ctx.f.value_type(*p);
        matches!(
            ty,
            Type::I64 | Type::I32 | Type::F64 | Type::Bool | Type::Ptr
        ) || ty.is_refcounted()
    });
    let plain = crate::ssa_lower_call_vtable_dispatch::by_name::dispatchable(&m)
        && boxed_ok
        && !accessor
        && ret_ok
        && !undef_param
        && !ctx.suspend_body
        && !ast.gen_env_methods.contains_key(name)
        && !ast.abstract_methods.contains(base)
        && ctx.f.params.len() == params.len()
        && crate::ssa_lower_pass_1::hidden_argc_pos(ast, name, params).is_none();
    plain.then_some(m)
}

/// The class tags of the rows laid out otherwise than this body's
/// `this`; `None` when some row cannot be told apart by its tag, or is
/// laid out otherwise and still runs this body as its own.
fn foreign_tags(ctx: &LowerCtx<'_>, (name, view): (&str, &str), m: &str) -> Option<Vec<u32>> {
    let Type::Obj(sid) = ctx.locals.get("__this")?.ty else {
        return None;
    };
    let own = &ctx.struct_layouts[sid.0 as usize];
    let this_fid = *ctx.fn_table.get(name)?;
    let ret_of = |f| ctx.signatures.get(&f).copied();
    let mut tags = Vec::new();
    for row in ctx.proofs.views().held_rows(view) {
        let layout =
            crate::ssa_lower::proofs::row_layout(row, ctx.fn_table, ret_of, ctx.struct_layouts)?;
        let alike = layout.get(..own.len()) == Some(own.as_slice());
        if alike && !ctx.laid_views().sig_apart(view, row) {
            continue;
        }
        let body =
            crate::ssa_lower_module_metadata_vtables::row_body(ctx.ast, ctx.fn_table, row, m);
        // the by-name call must land in a body that reads the instance
        // as it is, never back in a typed one such as this
        let table = by_name::table_body(ctx.ast, ctx.fn_table, row, m);
        if body == Some(this_fid) || table != by_name::TableBody::Own {
            return None;
        }
        tags.push(row_tag(ctx, row)?);
    }
    Some(tags)
}

/// The class tag the instances of `row` wear: a class's own, or the
/// one a generic factory's instances get (`AnonStampPool::assign_generic`).
fn row_tag(ctx: &LowerCtx<'_>, row: &str) -> Option<u32> {
    let Some((base, _)) = row.split_once("$$") else {
        return ctx.class_name_to_tag.get(row).copied();
    };
    ctx.class_name_to_tag.get(base)?;
    let factory = format!("__new_{row}");
    let ret = ctx.signatures.get(ctx.fn_table.get(&factory)?)?;
    let Type::Obj(sid) = *ret else {
        return None;
    };
    let mut pool = ctx.anon_stamp_pool.borrow_mut();
    Some(pool.assign_generic((&factory, false), sid, base.to_string()))
}

/// On entry: an instance wearing one of the `foreign` tags is called
/// again by name and its answer returned; every other one runs the
/// body.
fn emit_check(ctx: &mut LowerCtx<'_>, m: &str, foreign: &[u32]) {
    let this = Operand::Value(ctx.f.params[0]);
    let tag = Operand::Value(crate::ssa_lower::load_obj_class_tag(ctx, this));
    let mut hit: Option<Operand> = None;
    for t in foreign {
        let eq = ctx.f.append_inst(
            ctx.cur_block,
            InstKind::ICmp(IPred::Eq, tag, Operand::ConstI64(i64::from(*t))),
            Type::Bool,
            None,
        );
        let eq = Operand::Value(eq);
        hit = Some(match hit {
            None => eq,
            Some(h) => {
                let or = InstKind::BinOp(BinOp::Or, h, eq);
                Operand::Value(ctx.f.append_inst(ctx.cur_block, or, Type::Bool, None))
            }
        });
    }
    let Some(cond) = hit else {
        return;
    };
    let (by_name, body) = (ctx.f.add_block(), ctx.f.add_block());
    ctx.f.set_term(
        ctx.cur_block,
        Terminator::CondBr {
            cond,
            then_blk: by_name,
            else_blk: body,
        },
    );
    ctx.cur_block = by_name;
    let ret = ctx.f.ret;
    let v = call_by_name(ctx, m);
    let term = match ret {
        Type::Void => {
            ctx.emit_drop_value(Operand::Value(v), Type::Any);
            Terminator::Ret(None)
        }
        _ => Terminator::Ret(Some(
            crate::ssa_lower_call_vtable_dispatch::by_name::answer(ctx, v, ret),
        )),
    };
    ctx.f.set_term(ctx.cur_block, term);
    ctx.cur_block = body;
}

/// `this.m(params…)` through the any lane, every value boxed as it
/// is: the parameters are borrowed, and boxing takes no reference.
fn call_by_name(ctx: &mut LowerCtx<'_>, m: &str) -> crate::ssa::ValueId {
    let params = ctx.f.params.clone();
    let argc = params.len() - 1;
    let argv = ctx.f.append_inst(
        crate::ssa::BlockId(0),
        InstKind::AllocaBytes((argc.max(1) * 8) as u64),
        Type::Ptr,
        Some("__guard_argv"),
    );
    for (i, p) in params[1..].iter().enumerate() {
        let boxed = ctx.box_to_any(Operand::Value(*p));
        let store = InstKind::Store(boxed, Operand::Value(argv), (i * 8) as u64);
        ctx.f.append_void(ctx.cur_block, store);
    }
    let recv = ctx.box_to_any(Operand::Value(params[0]));
    let name_str = ctx.intern_string_literal(m);
    let call = InstKind::Call(
        ctx.intrinsics.any_method_call,
        vec![
            recv,
            Operand::ConstI64(torajs_rc::any_method_id(m)),
            Operand::Value(name_str),
            Operand::ConstI64(0),
            Operand::ConstPtrNull,
            Operand::Value(argv),
            Operand::ConstI64(argc as i64),
        ],
    );
    let v = ctx.f.append_inst(ctx.cur_block, call, Type::Any, None);
    ctx.emit_throw_check_owned(None, Operand::Value(v), Type::Any);
    v
}

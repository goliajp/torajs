//! The kernel calls behind the global `URL` class
//! (`ast::injected_globals::url`): `__torajs_url_parse(input, base,
//! flags)` answers the href of the parsed URL, `__torajs_url_part(href,
//! which)` one component of it, `__torajs_url_inspect(href)` what a
//! console method prints for it. Only the parse raises the class's
//! `TypeError`s: for an input that is not a URL, and for one whose
//! domain (or whose origin, a `blob` URL's) the parser cannot decide,
//! so the other two answer for every URL constructed.
//! `__torajs_url_inspect_install()` tells the runtime's value
//! printer which class tags are a `URL`, for the instances it meets
//! where the checker saw none (in an `any` value, a field, a
//! collection). They live in their own runtime archive, torajs-url-rt,
//! which only a program naming them links. Routed here from the
//! synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ssa::id_hash::HashMap;

use crate::ast::ExprId;
use crate::ssa::{FuncId, InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const PARSE: &str = "__torajs_url_parse";
pub(crate) const PART: &str = "__torajs_url_part";
pub(crate) const INSPECT: &str = "__torajs_url_inspect";
pub(crate) const INSTALL: &str = "__torajs_url_inspect_install";

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    Some(match name {
        PARSE => T::Function(vec![T::String, T::String, T::Number], Box::new(T::String)),
        PART => T::Function(vec![T::String, T::Number], Box::new(T::String)),
        INSPECT => T::Function(vec![T::String], Box::new(T::String)),
        INSTALL => T::Function(vec![], Box::new(T::Void)),
        _ => return None,
    })
}

/// Declare the parse, part and install kernels; the caller does so
/// only when the program names one.
pub(crate) fn declare(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    // the strings borrowed, an owned Str answered
    let parse_params = [Type::Str, Type::Str, Type::F64];
    declare_intrinsic(module, fn_table, PARSE, &parse_params, Type::Str);
    declare_intrinsic(module, fn_table, PART, &[Type::Str, Type::F64], Type::Str);
    declare_intrinsic(module, fn_table, INSTALL, &[Type::I64], Type::Void);
    module.url_inspect_install = true;
}

/// Declare the inspect kernel, for a program that prints a `URL`.
pub(crate) fn declare_inspect(module: &mut Module, fn_table: &mut HashMap<String, FuncId>) {
    declare_intrinsic(module, fn_table, INSPECT, &[Type::Str], Type::Str);
}

/// Whether the kernel call `name` may record a pending throw: the
/// parse only.
pub(crate) fn raises(name: &str) -> bool {
    name == PARSE
}

/// The string arguments go in borrowed and are released after the
/// call; the number goes in as a double. A kernel call that may record
/// a pending throw ([`raises`]) is checked once the arguments are
/// released.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    if name == INSTALL {
        return args.is_empty().then(|| lower_install(ctx));
    }
    let (strings, numbers) = match name {
        PARSE => (2, 1),
        PART => (1, 1),
        _ => (1, 0),
    };
    if args.len() != strings + numbers {
        return None;
    }
    let mut ops = Vec::with_capacity(args.len());
    // each lowered argument, and the Str made from it when it was not
    // one already (a substring view)
    let mut lowered = Vec::with_capacity(strings);
    for &arg in &args[..strings] {
        let raw = ctx.lower_expr(arg);
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        lowered.push((arg, raw, made));
    }
    if numbers == 1 {
        let number = ctx.lower_expr(args[strings]);
        ops.push(ctx.coerce_to_f64(number));
    }
    let f = ctx.fn_table[name];
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::Call(f, ops), Type::Str, None);
    for (arg, raw, made) in lowered {
        if let Some(made) = made {
            ctx.emit_drop_value(made, Type::Str);
        }
        ctx.release_owned_temp(arg, &raw);
    }
    if raises(name) {
        ctx.emit_throw_check(None);
    }
    Some(Operand::Value(v))
}

/// One install call for each class tag a `URL` instance can wear: the
/// class's, each subclass's, and each specialization's of a generic
/// subclass. The printer looks a hook up by the exact tag, never by the
/// class's name, which a class expression `class URL {}` shares.
fn lower_install(ctx: &mut LowerCtx<'_>) -> Operand {
    use crate::ssa_lower_instanceof::tags::{descendant_tags, specialization_tags};
    let class = crate::ast::injected_globals::url::NAME;
    let mut tags = descendant_tags(&ctx.ast.class_parents, ctx.class_name_to_tag, class);
    tags.extend(specialization_tags(ctx, class));
    let f = ctx.fn_table[INSTALL];
    let cur_block = ctx.cur_block;
    for tag in tags {
        let args = vec![Operand::ConstI64(i64::from(tag))];
        ctx.f.append_void(cur_block, InstKind::Call(f, args));
    }
    Operand::ConstI64(0)
}

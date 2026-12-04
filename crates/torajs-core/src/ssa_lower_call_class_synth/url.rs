//! The kernel calls behind the global `URL` and `URLSearchParams`
//! classes (`ast::injected_globals::url`): `__torajs_url_parse(input,
//! base, flags)` answers the href of the parsed URL,
//! `__torajs_url_part(href, which)` one component of it,
//! `__torajs_url_set(href, which, value)` the href after a setter ran,
//! `__torajs_url_inspect(href)` what a console method prints for it, and
//! `__torajs_url_form_decode(s)` / `__torajs_url_form_encode(s)` one
//! name or value of a `URLSearchParams` list decoded or encoded, and
//! `__torajs_url_form_pairs(pairs)` the list of a `string[][]`
//! serialized. Only the parse, the set and the pairs raise the classes'
//! `TypeError`s: for an input that is not a URL, for one whose domain
//! (or whose origin, a `blob` URL's) the parser cannot decide, and for
//! an element that is not a pair, so the others answer for every URL
//! constructed. `__torajs_url_inspect_install(boxed)` and
//! `__torajs_url_params_inspect_install()` tell the runtime's value
//! printer which class tags are a `URL` or a `URLSearchParams`, for the
//! instances it meets where the checker saw none (in an `any` value, a
//! field, a collection). They live in their own runtime archive,
//! torajs-url-rt, which only a program naming them links. Routed here
//! from the synthesized-name dispatch in `ssa_lower_call_class_synth`.
//!
//! Declared only for a program that calls them, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ast::{Ast, Expr, ExprId};
use crate::ssa::{InstKind, Module, Operand, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee names this file lowers.
pub(crate) const PARSE: &str = "__torajs_url_parse";
pub(crate) const PART: &str = "__torajs_url_part";
pub(crate) const SET: &str = "__torajs_url_set";
pub(crate) const INSPECT: &str = "__torajs_url_inspect";
pub(crate) const INSTALL: &str = "__torajs_url_inspect_install";
pub(crate) const FORM_DECODE: &str = "__torajs_url_form_decode";
pub(crate) const FORM_ENCODE: &str = "__torajs_url_form_encode";
pub(crate) const FORM_PAIRS: &str = "__torajs_url_form_pairs";
pub(crate) const PARAMS_INSTALL: &str = "__torajs_url_params_inspect_install";

/// The string (`S`), number (`N`) and `string[][]` (`A`) parameters of
/// the kernels that answer a string.
/// With the kernel's name as declared.
fn params_of(name: &str) -> Option<(&'static str, &'static [u8])> {
    const KERNELS: [(&str, &[u8]); 7] = [
        (PARSE, b"SSN"),
        (PART, b"SN"),
        (SET, b"SNS"),
        (INSPECT, b"S"),
        (FORM_DECODE, b"S"),
        (FORM_ENCODE, b"S"),
        (FORM_PAIRS, b"A"),
    ];
    KERNELS.into_iter().find(|(k, _)| *k == name)
}

/// The checker's type of each kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    match name {
        INSTALL => return Some(T::Function(vec![T::Number], Box::new(T::Void))),
        PARAMS_INSTALL => return Some(T::Function(vec![], Box::new(T::Void))),
        _ => {}
    }
    let params = params_of(name)?.1.iter().map(|&p| match p {
        b'S' => T::String,
        b'A' => T::Array(Box::new(T::Array(Box::new(T::String)))),
        _ => T::Number,
    });
    Some(T::Function(params.collect(), Box::new(T::String)))
}

/// Declare each kernel `ast` names a call of, but the inspect kernel,
/// which [`declare_inspect`] declares.
pub(crate) fn declare(ast: &Ast, module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    for e in &ast.exprs {
        let Expr::Ident(n) = e else {
            continue;
        };
        let name = n.as_str();
        if fn_table.contains_key(name) {
            continue;
        }
        match name {
            INSTALL => {
                declare_intrinsic(
                    module,
                    fn_table,
                    INSTALL,
                    &[Type::I64, Type::I64],
                    Type::Void,
                );
                module.url_inspect_install = true;
            }
            PARAMS_INSTALL => {
                declare_intrinsic(module, fn_table, PARAMS_INSTALL, &[Type::I64], Type::Void);
                module.url_params_inspect_install = true;
            }
            INSPECT => {}
            _ => {
                if let Some((name, params)) = params_of(name) {
                    declare_kernel(module, fn_table, name, params);
                }
            }
        }
    }
}

/// Whether `name` is one of the kernels [`declare`] declares.
pub(crate) fn is_kernel(name: &str) -> bool {
    name == INSTALL || name == PARAMS_INSTALL || params_of(name).is_some()
}

/// The strings and arrays borrowed and the numbers as doubles, an owned
/// Str answered.
fn declare_kernel(
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    name: &'static str,
    params: &[u8],
) {
    let params: Vec<Type> = (params.iter())
        .map(|&p| match p {
            b'S' => Type::Str,
            b'A' => Type::Ptr,
            _ => Type::F64,
        })
        .collect();
    declare_intrinsic(module, fn_table, name, &params, Type::Str);
}

/// Declare the inspect kernel, for a program that prints a `URL`.
pub(crate) fn declare_inspect(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    declare_kernel(module, fn_table, INSPECT, b"S");
}

/// Whether the kernel call `name` may record a pending throw: the
/// parse, the set and the pairs.
pub(crate) fn raises(name: &str) -> bool {
    matches!(name, PARSE | SET | FORM_PAIRS)
}

/// The string and array arguments go in borrowed and are released after
/// the call; the numbers go in as doubles. A kernel call that may record
/// a pending throw ([`raises`]) is checked once the arguments are
/// released.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, name: &str, args: &[ExprId]) -> Option<Operand> {
    match name {
        INSTALL => return (args.len() == 1).then(|| lower_install(ctx, args[0])),
        PARAMS_INSTALL => return args.is_empty().then(|| lower_params_install(ctx)),
        _ => {}
    }
    let (_, params) = params_of(name)?;
    if args.len() != params.len() {
        return None;
    }
    let mut ops = Vec::with_capacity(args.len());
    // each lowered string argument, and the Str made from it when it was
    // not one already (a substring view)
    let mut lowered = Vec::with_capacity(args.len());
    for (&arg, &kind) in args.iter().zip(params) {
        let raw = ctx.lower_expr(arg);
        if kind == b'N' {
            ops.push(ctx.coerce_to_f64(raw));
            continue;
        }
        if kind == b'A' {
            ops.push(raw);
            lowered.push((arg, raw, None));
            continue;
        }
        let ty = ctx.operand_ty(&raw);
        let made = (ty != Type::Str).then(|| ctx.coerce_to_str(raw, ty));
        ops.push(made.unwrap_or(raw));
        lowered.push((arg, raw, made));
    }
    let f = ctx.fn_table.kernel(name).expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::call(f, ops), Type::Str, None);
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
/// `boxed` is the injected source's constant saying which layout the
/// class has.
fn lower_install(ctx: &mut LowerCtx<'_>, boxed: ExprId) -> Operand {
    let boxed = i64::from(matches!(ctx.ast.get_expr(boxed), Expr::Number(n) if *n != 0.0));
    use crate::ast::injected_globals::url;
    let class = url::class_name(ctx.ast, url::NAME);
    install_per_tag(ctx, INSTALL, class, &[Operand::ConstI64(boxed)])
}

/// One install call for each class tag a `URLSearchParams` instance can
/// wear, as for `URL`.
fn lower_params_install(ctx: &mut LowerCtx<'_>) -> Operand {
    use crate::ast::injected_globals::url;
    let class = url::class_name(ctx.ast, url::PARAMS);
    install_per_tag(ctx, PARAMS_INSTALL, class, &[])
}

pub(super) fn install_per_tag(
    ctx: &mut LowerCtx<'_>,
    kernel: &str,
    class: &str,
    rest: &[Operand],
) -> Operand {
    use crate::ssa_lower_instanceof::tags::{descendant_tags, specialization_tags};
    let mut tags = descendant_tags(&ctx.ast.class_parents, ctx.class_name_to_tag, class);
    tags.extend(specialization_tags(ctx, class));
    let f = ctx
        .fn_table
        .kernel(kernel)
        .expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    for tag in tags {
        let mut args = vec![Operand::ConstI64(i64::from(tag))];
        args.extend_from_slice(rest);
        ctx.f.append_void(cur_block, InstKind::call(f, args));
    }
    Operand::ConstI64(0)
}

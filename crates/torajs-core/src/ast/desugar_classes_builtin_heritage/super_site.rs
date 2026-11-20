//! The `super(...)` site rewrite inside an exotic-builtin subclass
//! ctor: which kernel call a given argument list becomes.
//!
//! §13.3.7.1 SuperCall evaluates the whole argument list left to
//! right before the parent's [[Construct]] runs, so every argument
//! keeps its place in the rewritten call. A site whose arguments the
//! kernel's operands take one to one calls the kernel; any other (a
//! spread argument, or arguments the builtin does not read, which are
//! still evaluated) packs its arguments first ([`rewrite_packed_site`]).

use super::is_typedarray_ctor;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt};

/// The ctor-side one-argument `super(v)` semantics kernel — `new
/// Array(len)` length semantics (§23.1.2.1) / the wrappers'
/// `[[*Data]] = To*(v)` coercion (§21.1.1.1 / §22.1.1.1 / §20.3.1.1).
/// `None` = no one-argument form exists (`Function`'s body-source
/// form needs dynamic compilation — the eval-shape seam).
fn exotic_super_kernel(parent: &str) -> Option<&'static str> {
    match parent {
        "Array" => Some("__torajs_arr_subclass_super_len"),
        "Number" => Some("__torajs_number_wrapper_subclass_super"),
        "String" => Some("__torajs_string_wrapper_subclass_super"),
        "Boolean" => Some("__torajs_boolean_wrapper_subclass_super"),
        "Promise" => Some("__torajs_promise_subclass_super"),
        "RegExp" => Some("__torajs_regex_subclass_super"),
        // §24.1.1.1 / §24.2.1.1 / §24.3.1.1 / §24.4.1.1 — the
        // iterable walk applied to the minted cell.
        "Map" => Some("__torajs_map_subclass_super"),
        "Set" => Some("__torajs_set_subclass_super"),
        "WeakMap" => Some("__torajs_weakmap_subclass_super"),
        "WeakSet" => Some("__torajs_weakset_subclass_super"),
        // §21.4.2.1 step 4 — the value ladder applied onto the mint.
        "Date" => Some("__torajs_date_subclass_super"),
        // §26.1.1.1 / §26.2.1.1 — the target / callback check and the
        // slot write, applied onto the minted cell.
        "WeakRef" => Some("__torajs_weakref_subclass_super"),
        "FinalizationRegistry" => Some("__torajs_finreg_subclass_super"),
        "Function" => None,
        p if is_typedarray_ctor(p) => Some("__torajs_typedarray_subclass_super"),
        _ => unreachable!("not an exotic subclassable builtin: {parent}"),
    }
}

/// Whether a bare `super()` is the builtin's no-argument ctor (a
/// no-op against the mint's default). Promise, WeakRef and
/// FinalizationRegistry throw on an undefined argument, so their
/// `super()` routes to the kernel with undefined.
fn exotic_super_zero_is_noop(parent: &str) -> bool {
    !matches!(parent, "Promise" | "WeakRef" | "FinalizationRegistry")
}

fn as_any(ast: &mut Ast, expr: ExprId) -> ExprId {
    ast.add_expr(Expr::As {
        expr,
        ty_ann: kw::any(),
    })
}

/// `[a0 as any, ...(xs as any), ...]` — the arguments evaluated in
/// source order into one `any[]` cell. A spread argument stays a
/// spread element (its iteration is part of the same left-to-right
/// walk, §13.3.8.1), over its operand read as `any` so that every
/// element it yields lands boxed.
fn packed_args(ast: &mut Ast, args: &[ExprId]) -> ExprId {
    let elems = args
        .iter()
        .map(|&a| match ast.exprs[a.0 as usize] {
            Expr::Spread { expr } => {
                let expr = as_any(ast, expr);
                ast.add_expr(Expr::Spread { expr })
            }
            _ => as_any(ast, a),
        })
        .collect();
    ast.add_expr(Expr::Array(elems))
}

/// How many leading arguments the builtin's [[Construct]] reads at
/// most: the elements and components forms read them all, RegExp a
/// pattern and flags (§22.2.4.1), a typed array three (§23.2.5.1),
/// the rest one (§27.2.3.1, §24.x.1.1, §26.x.1.1, the wrappers).
fn slots_read(p: &str) -> usize {
    match p {
        "Array" | "Date" => 1,
        "RegExp" => 2,
        p if is_typedarray_ctor(p) => 3,
        _ => 1,
    }
}

/// Rewrite one `super(args)` site (expr `eid`) of class `cname`
/// whose exotic builtin parent is `p` into its kernel call.
pub(super) fn rewrite_exotic_super_site(
    ast: &mut Ast,
    cname: &str,
    p: &str,
    eid: ExprId,
    args: &[ExprId],
) {
    let spread = args
        .iter()
        .any(|a| matches!(ast.exprs[a.0 as usize], Expr::Spread { .. }));
    if spread || args.len() > slots_read(p) {
        rewrite_packed_site(ast, cname, p, eid, args);
        return;
    }
    if args.is_empty() && exotic_super_zero_is_noop(p) {
        ast.exprs[eid.0 as usize] = Expr::Ident("undefined".into());
        return;
    }
    let kernel = match args.len() {
        2 if p == "RegExp" => "__torajs_regex_subclass_super_flags",
        _ => one_arg_kernel(cname, p),
    };
    let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
    let mut call_args = vec![ast.add_expr(Expr::This)];
    call_args.extend_from_slice(args);
    // a typed array's missing slots, and the one argument of a
    // builtin whose `super()` is not its no-argument form, are
    // undefined
    let width = if is_typedarray_ctor(p) { 3 } else { 1 };
    while call_args.len() < width + 1 {
        call_args.push(ast.add_expr(Expr::Ident("undefined".to_string())));
    }
    ast.exprs[eid.0 as usize] = Expr::Call {
        callee,
        args: call_args,
    };
}

/// The kernel of the builtin's one-argument form.
fn one_arg_kernel(cname: &str, p: &str) -> &'static str {
    exotic_super_kernel(p).unwrap_or_else(|| {
        panic!(
            "M5.N: `{cname} extends {p}` — this super(...) argument form \
             is not yet supported for an exotic builtin parent"
        )
    })
}

const PACKED_THIS: &str = "__superpacked_this";
const PACKED_ARGS: &str = "__superpacked_args";

/// A `super(...)` site whose arguments do not map one to one onto the
/// kernel's operands: a spread argument, or more arguments than the
/// builtin reads. Which form the builtin takes depends on how many
/// arguments there are (`new Array(n)` reads a length, `new Array(a,
/// b)` the elements; `new Date()` is now, `new Date(v)` a value, `new
/// Date(y, m)` components), and a spread says that only at run time.
/// The arguments are evaluated into one packed `any[]` and handed, with
/// the receiver, to a function that picks the form by the packed
/// list's length, as the rest-parameter default ctor does for
/// `__superargs` (`desugar_classes_builtin_heritage_rest`); the packed
/// list is that function's argument, released when it returns.
///
/// ```text
/// ((t: any, a: any[]): any =>
///   a.length === 0 ? <none> : a.length === 1 ? K1(t, a[0]) : Kn(t, a))
///   (this, [x as any, ...(xs as any)])
/// ```
fn rewrite_packed_site(ast: &mut Ast, cname: &str, p: &str, eid: ExprId, args: &[ExprId]) {
    let packed = packed_args(ast, args);
    let body = packed_dispatch(ast, cname, p);
    let param = |name: &str, ty: &str| Param {
        name: name.to_string(),
        type_ann: Some(ty.to_string()),
        default: None,
        is_rest: false,
    };
    let callee = ast.add_expr(Expr::ArrowFn {
        params: vec![
            param(PACKED_THIS, kw::ANY),
            param(PACKED_ARGS, kw::ANY_ARRAY),
        ],
        return_type: Some(kw::any()),
        body: vec![Stmt::Return(Some(body))],
    });
    let this = ast.add_expr(Expr::This);
    ast.exprs[eid.0 as usize] = Expr::Call {
        callee,
        args: vec![this, packed],
    };
}

/// The body of [`rewrite_packed_site`]'s function.
fn packed_dispatch(ast: &mut Ast, cname: &str, p: &str) -> ExprId {
    let ident = |ast: &mut Ast, n: &str| ast.add_expr(Expr::Ident(n.to_string()));
    let slot = |ast: &mut Ast, i: usize| {
        let obj = ident(ast, PACKED_ARGS);
        let index = ast.add_expr(Expr::Number(i as f64));
        ast.add_expr(Expr::Index { obj, index })
    };
    let kernel_call = |ast: &mut Ast, kernel: &str, rest: Vec<ExprId>| {
        let callee = ident(ast, kernel);
        let mut args = vec![ident(ast, PACKED_THIS)];
        args.extend(rest);
        ast.add_expr(Expr::Call { callee, args })
    };
    let length_is = |ast: &mut Ast, n: f64| {
        let obj = ident(ast, PACKED_ARGS);
        let left = ast.add_expr(Expr::Member {
            obj,
            name: "length".to_string(),
        });
        let right = ast.add_expr(Expr::Number(n));
        ast.add_expr(Expr::BinOp {
            op: BinOp::Eq,
            left,
            right,
        })
    };
    let ternary = |ast: &mut Ast, cond, then_branch, else_branch| {
        ast.add_expr(Expr::Ternary {
            cond,
            then_branch,
            else_branch,
        })
    };
    // §23.2.5.1 reads three slots whatever the count
    if is_typedarray_ctor(p) {
        let slots = (0..3).map(|i| slot(ast, i)).collect();
        return kernel_call(ast, "__torajs_typedarray_subclass_super", slots);
    }
    let one_kernel = one_arg_kernel(cname, p);
    let none = if exotic_super_zero_is_noop(p) {
        ident(ast, "undefined")
    } else {
        let undefined = ident(ast, "undefined");
        kernel_call(ast, one_kernel, vec![undefined])
    };
    let first = slot(ast, 0);
    let one = kernel_call(ast, one_kernel, vec![first]);
    let many = match p {
        "Array" | "Date" => {
            let kernel = match p {
                "Array" => "__torajs_arr_subclass_super_elems",
                _ => "__torajs_date_subclass_super_components",
            };
            let all = ident(ast, PACKED_ARGS);
            Some(kernel_call(ast, kernel, vec![all]))
        }
        "RegExp" => {
            let (pattern, flags) = (slot(ast, 0), slot(ast, 1));
            let kernel = "__torajs_regex_subclass_super_flags";
            Some(kernel_call(ast, kernel, vec![pattern, flags]))
        }
        _ => None,
    };
    let some = match many {
        Some(many) => {
            let is_one = length_is(ast, 1.0);
            ternary(ast, is_one, one, many)
        }
        None => one,
    };
    let is_none = length_is(ast, 0.0);
    ternary(ast, is_none, none, some)
}

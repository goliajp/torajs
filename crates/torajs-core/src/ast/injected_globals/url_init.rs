//! The `init` of `new URLSearchParams(init)` that is not a string.
//!
//! The constructor's parameter stays `string`: a union of the four
//! forms the interface takes would be lowered through the dynamic
//! `any` lane. The checker records an argument of another type and the
//! hand-over rewrites it into the string whose name-value list is the
//! same, the serialization of the list, which the constructor parses
//! back unchanged. Where the type alone tells the list, it is read
//! without the dynamic lane:
//!
//! - another `URLSearchParams` `p` becomes `p.toString()`, while
//!   nothing can make that differ from what its `@@iterator` yields;
//! - a `string[][]` becomes the pairs kernel's answer, which raises
//!   the interface's `TypeError` for an element that is not a pair;
//! - an object literal whose members are all strings, written in the
//!   order its own properties enumerate (array indexes first, ascending,
//!   no key twice), becomes the members encoded and joined.
//!
//! Any other argument (a variable holding an object, whose value may
//! have members its type does not name and enumerates them in its own
//! order; a literal whose members enumerate in another order than they
//! evaluate; an `any` or a union) is handed as `any` to the helper
//! ([`super::url_src::INIT_FN_SRC`]), which converts it as WebIDL
//! converts the constructor's union. The injection declares the helper
//! for a program with an `init` that is not a string literal, before
//! any type is known; a program that never calls it does not link it.

use std::collections::HashMap;

use super::super::{Ast, BinOp, Expr, ExprId, PropKey};
use crate::check::Type;
use crate::ssa_lower_call_class_synth::url as kernels;

/// How an argument is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Init {
    Params,
    Pairs,
    Record,
    /// Through the helper, as `any`.
    Dynamic,
}

/// The helper a dynamic `init` is handed to.
pub(super) const INIT_FN: &str = "__URLSearchParams_init";

/// How the argument `arg`, of type `ty`, is read; `None` when the
/// program has no helper (its constructor calls all take a string
/// literal, so no other argument reaches here). `iter_hooked` says the
/// program may install an `@@iterator` by assignment or definition.
pub(super) fn form(ast: &Ast, arg: ExprId, ty: &Type, iter_hooked: bool) -> Option<Init> {
    match ty {
        Type::ClassRef(c) if c == super::url::PARAMS && !iter_hooked && fixed_list(ast) => {
            Some(Init::Params)
        }
        Type::Array(inner) if matches!(&**inner, Type::Array(s) if **s == Type::String) => {
            Some(Init::Pairs)
        }
        Type::Struct(fields)
            if fields.optional().is_empty()
                && fields.iter().all(|(_, t)| *t == Type::String)
                && literal_in_order(ast, arg, fields.iter().map(|(n, _)| n)) =>
        {
            Some(Init::Record)
        }
        _ => helper(ast).then_some(Init::Dynamic),
    }
}

/// Another `URLSearchParams` reads as its `toString()`, which is the
/// list its `@@iterator` yields (WebIDL's sequence branch of the
/// conversion) only while neither can be replaced. Besides an
/// `@@iterator` installed by assignment (the caller's `iter_hooked`),
/// either is replaced by a subclass (its own methods, and a `toString`
/// that then dispatches on the receiver's class, which a call the
/// rewrite makes is not set up for), by a write to a member named
/// `toString`, through `URLSearchParams.prototype`, or by a call that
/// defines, copies or reparents properties. The last two are spelled by
/// name: a program that reaches the prototype under another name is not
/// seen.
fn fixed_list(ast: &Ast) -> bool {
    let subclassed = (ast.class_parents.values()).any(|p| p.as_deref() == Some(super::url::PARAMS));
    !subclassed && !ast.exprs.iter().any(|e| replaces_member(ast, e))
}

/// One expression of the program that may replace the `toString` or
/// `@@iterator` of a `URLSearchParams`. A defining call whose target is
/// `this`, another class or its prototype (the injected `TextEncoder`
/// and `DOMException` spell those) cannot.
fn replaces_member(ast: &Ast, e: &Expr) -> bool {
    let named = |e: ExprId, n: &str| matches!(ast.get_expr(e), Expr::Ident(i) if i == n);
    match e {
        Expr::Assign { target, .. } => match ast.get_expr(*target) {
            Expr::Member { name, .. } => name == "toString",
            Expr::Index { index, .. } => {
                matches!(ast.get_expr(*index), Expr::String(s) if s == "toString")
            }
            _ => false,
        },
        Expr::Member { obj, name } => name == "prototype" && named(*obj, super::url::PARAMS),
        Expr::Call { callee, args } => {
            let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                return false;
            };
            let defines = matches!(
                name.as_str(),
                "defineProperty" | "defineProperties" | "setPrototypeOf" | "assign"
            );
            let other_class = |e: ExprId| match ast.get_expr(e) {
                Expr::Ident(n) => n != super::url::PARAMS && ast.class_parents.contains_key(n),
                _ => false,
            };
            let other = args.first().is_some_and(|&a| match ast.get_expr(a) {
                Expr::This => true,
                Expr::Ident(n) if n == "__this" => true,
                Expr::Member { obj, name } => name == "prototype" && other_class(*obj),
                _ => other_class(a),
            });
            defines && (named(*obj, "Object") || named(*obj, "Reflect")) && !other
        }
        _ => false,
    }
}

/// A spread among the arguments of a call that reaches the constructor
/// (`super(...a)`, `new Q(...xs)`) would ride the runtime spread lane,
/// which hands the `init` to the `string` parameter unconverted. The
/// constructor reads one argument, so the arguments from the `init` on
/// become the one argument `[...][0]`: it evaluates and spreads what the
/// call would, and its type then tells how the `init` is read, as for
/// any other argument. Run after the class desugar, which spells both
/// calls; a program without the injected class pays one lookup.
#[inline]
pub(crate) fn spread_args(ast: &mut Ast) {
    if ast.class_parents.contains_key(super::url::PARAMS) {
        spread_args_in(ast);
    }
}

#[inline(never)]
fn spread_args_in(ast: &mut Ast) {
    for i in 0..ast.exprs.len() {
        let Expr::Call { callee, args } = &ast.exprs[i] else {
            continue;
        };
        let Expr::Ident(f) = ast.get_expr(*callee) else {
            continue;
        };
        let k = if f.starts_with("__new_") { 0 } else { 2 };
        let spread = |a: &ExprId| matches!(ast.get_expr(*a), Expr::Spread { .. });
        if !args.get(k..).is_some_and(|rest| rest.iter().any(spread))
            || !super::url::init_slot(ast, f, k)
        {
            continue;
        }
        let (callee, mut args) = (*callee, args.clone());
        let obj = ast.add_expr(Expr::Array(args.split_off(k)));
        let index = ast.add_expr(Expr::Number(0.0));
        args.push(ast.add_expr(Expr::Index { obj, index }));
        ast.exprs[i] = Expr::Call { callee, args };
    }
}

/// The program has the helper the injection declares, not one of its
/// own by that name.
pub(super) fn helper(ast: &Ast) -> bool {
    !ast.source_dunder_idents.contains(INIT_FN) && super::super::toplevel_binds(ast, INIT_FN)
}

/// The argument `arg` rewritten as the string its form reads as.
pub(super) fn rewrite(
    ast: &mut Ast,
    arg: ExprId,
    init: Init,
    types: &mut HashMap<ExprId, Type>,
) -> ExprId {
    match init {
        Init::Params => {
            let name = "toString".to_string();
            let callee = ast.add_expr(Expr::Member { obj: arg, name });
            types.insert(callee, Type::Function(vec![], Box::new(Type::String)));
            typed(
                ast,
                types,
                Expr::Call {
                    callee,
                    args: vec![],
                },
            )
        }
        Init::Pairs => kernel_call(ast, types, kernels::FORM_PAIRS, arg),
        Init::Dynamic => {
            let ty_ann = "any".to_string();
            let arg = ast.add_expr(Expr::As { expr: arg, ty_ann });
            types.insert(arg, Type::Any);
            let callee = ast.add_expr(Expr::Ident(INIT_FN.to_string()));
            let fn_ty = Type::Function(vec![Type::Any], Box::new(Type::String));
            types.insert(callee, fn_ty);
            let args = vec![arg];
            typed(ast, types, Expr::Call { callee, args })
        }
        Init::Record => {
            let Expr::ObjectLit { fields } = ast.get_expr(arg).clone() else {
                unreachable!("a record init is an object literal");
            };
            let mut out: Option<ExprId> = None;
            for (key, value) in fields {
                let key = typed(ast, types, Expr::String(key.as_wtf8().to_owned()));
                let mut piece = kernel_call(ast, types, kernels::FORM_ENCODE, key);
                let eq = typed(ast, types, Expr::String("=".into()));
                piece = concat(ast, types, piece, eq);
                let value = kernel_call(ast, types, kernels::FORM_ENCODE, value);
                piece = concat(ast, types, piece, value);
                out = Some(match out {
                    None => piece,
                    Some(prev) => {
                        let amp = typed(ast, types, Expr::String("&".into()));
                        let prev = concat(ast, types, prev, amp);
                        concat(ast, types, prev, piece)
                    }
                });
            }
            out.unwrap_or_else(|| typed(ast, types, Expr::String("".into())))
        }
    }
}

/// Whether `arg` is an object literal whose keys are its type's member
/// names `members`, one each and in the same order, that evaluate in
/// the order they enumerate: no key twice, and the array indexes first,
/// ascending (§10.1.11.1). A spread or accessor entry is stored under a
/// key no member is named, so such a literal is read at run time.
fn literal_in_order<'a>(
    ast: &Ast,
    arg: ExprId,
    members: impl ExactSizeIterator<Item = &'a PropKey>,
) -> bool {
    let Expr::ObjectLit { fields } = ast.get_expr(arg) else {
        return false;
    };
    let mut prev: Option<(u8, u64)> = None;
    let mut seen = std::collections::HashSet::new();
    fields.len() == members.len()
        && fields.iter().zip(members).all(|((k, _), m)| {
            let rank = index_of(k).map_or((1, 0), |i| (0, i));
            let ordered = prev.is_none_or(|p| p < rank || (p.0 == 1 && rank.0 == 1));
            prev = Some(rank);
            k == m && ordered && seen.insert(k)
        })
}

/// The key as an array index (a canonical numeric string below
/// 2^32 - 1).
fn index_of(key: &PropKey) -> Option<u64> {
    let s = key.as_wtf8().as_str()?;
    let n: u64 = s.parse().ok()?;
    (n < u64::from(u32::MAX) && n.to_string() == s).then_some(n)
}

fn typed(ast: &mut Ast, types: &mut HashMap<ExprId, Type>, e: Expr) -> ExprId {
    let id = ast.add_expr(e);
    types.insert(id, Type::String);
    id
}

fn kernel_call(
    ast: &mut Ast,
    types: &mut HashMap<ExprId, Type>,
    kernel: &str,
    arg: ExprId,
) -> ExprId {
    let callee = ast.add_expr(Expr::Ident(kernel.to_string()));
    types.insert(
        callee,
        kernels::kernel_ty(kernel).expect("a URL kernel is typed"),
    );
    typed(
        ast,
        types,
        Expr::Call {
            callee,
            args: vec![arg],
        },
    )
}

fn concat(ast: &mut Ast, types: &mut HashMap<ExprId, Type>, left: ExprId, right: ExprId) -> ExprId {
    let op = BinOp::Add;
    typed(ast, types, Expr::BinOp { op, left, right })
}

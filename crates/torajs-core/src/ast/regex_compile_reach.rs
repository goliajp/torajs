//! Whether anything in the program may call Annex B §B.2.4.1 `compile`
//! on some RegExp. `compile` re-initialises the object in place — its
//! source, flags and capture count — so a call compiled from the
//! pattern a literal spells is right only while the answer is no.
//!
//! Read off the arena alone, before any type is known, so the answer
//! is the cautious one: a method reached through a key the program
//! does not spell may be `compile`. It is yes when the program
//!
//! - spells `compile` as a member name, a string or an identifier, or
//!   has a string holding it (source text handed to `eval` or
//!   `Function`);
//! - reads, calls or writes `o[k]` (or `o?.[k]`) with `k` neither a number literal
//!   nor a string literal other than `"compile"`;
//! - names `Reflect`, `getOwnPropertyDescriptor` or
//!   `getOwnPropertyDescriptors`, which hand a method out by a
//!   run-time key.
//!
//! A `with` body has been desugared to spelled member reads by now, so
//! a `compile` reached through one is spelled.

use std::collections::HashMap;

use super::{Ast, Expr, ExprId};
use crate::check::Type;

/// `e` spells `compile`.
pub(crate) fn spells_compile(e: &Expr) -> bool {
    match e {
        Expr::Ident(n) => n == "compile",
        Expr::String(s) => s.as_bytes() == b"compile",
        Expr::Member { name, .. } | Expr::OptChain { name, .. } => name == "compile",
        _ => false,
    }
}

const BY_KEY: [&str; 3] = [
    "Reflect",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
];

pub(crate) fn compile_reachable(ast: &Ast) -> bool {
    reachable(ast, |_, index| !spelled_key(ast.get_expr(index)))
}

/// [`compile_reachable`] once the checker has typed the program: a
/// computed key counts only when its receiver may be a RegExp and the
/// key may be something other than a number, since `compile` is
/// reached only as a property of a RegExp (or of an object a RegExp
/// inherits from) under a string key. An untyped operand counts.
pub(crate) fn compile_reachable_typed(ast: &Ast, types: &HashMap<ExprId, Type>) -> bool {
    use crate::builtin_proto_shadow::typed_exec::{is_numeric, may_hold_regexp};
    reachable(ast, |obj, index| {
        !spelled_key(ast.get_expr(index))
            && types.get(&obj).is_none_or(|t| may_hold_regexp(ast, t))
            && types.get(&index).is_none_or(|t| !is_numeric(t))
    })
}

fn reachable(ast: &Ast, by_key: impl Fn(ExprId, ExprId) -> bool) -> bool {
    ast.exprs.iter().any(|e| {
        spells_compile(e)
            || match e {
                Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::OptChain { name: n, .. } => {
                    BY_KEY.contains(&n.as_str())
                }
                Expr::String(s) => holds_compile(s.as_bytes()),
                Expr::Index { obj, index } | Expr::OptIndex { obj, index } => by_key(*obj, *index),
                _ => false,
            }
    })
}

fn holds_compile(s: &[u8]) -> bool {
    s.windows(7).any(|w| w == b"compile")
}

fn spelled_key(k: &Expr) -> bool {
    match k {
        Expr::Number(_) => true,
        Expr::String(s) => s.as_bytes() != b"compile",
        _ => false,
    }
}

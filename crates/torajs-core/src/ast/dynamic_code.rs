//! Can this program run source text it did not ship compiled?
//!
//! ECMA-262 has two doors to it: `eval` (§19.2.1) and the Function
//! constructor (§20.2.1.1). Every whole-program proof that assumes it
//! sees all the code the program runs gives up when the program can
//! reach either door, and each used to keep its own spelling of the
//! two names. They read this one instead, as does the parser's census
//! ([`super::source_dunder_idents::ProgramCensus`]), so the name set is
//! written once.
//!
//! Where a proof looks for a name (a bare identifier, a member, a
//! string key) is still the proof's own: it knows which roads its
//! assumption depends on.
//!
//! The Function constructor is also reached without its name, as any
//! function's `constructor` (§20.2.3.1), and the generator, async and
//! async generator function constructors only that way (§27.3.3.1,
//! §27.7.3.1, §27.4.3.1). [`constructor_reaches_code`] is that road.

use std::collections::HashMap;

use super::{Ast, BinOp, Expr, ExprId, UnaryOp};
use crate::check::Type;

/// A global whose value runs a string as code: `eval` or `Function`.
pub(crate) fn names_code_global(name: &str) -> bool {
    matches!(name, "eval" | "Function")
}

/// Names whose read may hand the program a value that runs a string as
/// code (`eval`, `Function`, a function's `constructor`) or the
/// reflection that reads one by a key it does not spell (`Reflect`,
/// the descriptor getters).
const CODE_ROAD_NAMES: [&str; 6] = [
    "eval",
    "Function",
    "constructor",
    "Reflect",
    "getOwnPropertyDescriptor",
    "getOwnPropertyDescriptors",
];

/// May the program call a value that runs a string as code: eval
/// through a value, the Function constructor, or a generator / async
/// function constructor? Those values are reached only by a read: the
/// global object's `eval` / `Function` (spelled, or a computed key on
/// it), any function's `constructor` (spelled, destructured, or a
/// computed key), or a reflection read of either (`Reflect.get`, the
/// descriptor getters). None of the properties is enumerable, so no
/// key-less walk (`for in`, `Object.values`, a spread) yields one.
/// Upper bound: the answer is false only when no such read is written.
pub(crate) fn may_reach_code_values(ast: &Ast) -> bool {
    if ast.census.eval || ast.census.constructor_key || ast.has_with_stmt {
        return true;
    }
    let named = |n: &str| CODE_ROAD_NAMES.contains(&n);
    ast.exprs.iter().any(|e| match e {
        Expr::Ident(n) | Expr::Member { name: n, .. } | Expr::OptChain { name: n, .. } => named(n),
        Expr::Index { index, .. } | Expr::OptIndex { index, .. } => match ast.get_expr(*index) {
            Expr::Number(_) => false,
            Expr::String(s) => s.as_str().is_none_or(named),
            _ => true,
        },
        _ => false,
    })
}

/// Some `constructor` read may hand the program a constructor that
/// runs a string as code: its receiver may be a function, and what it
/// reads is used for more than its `name` or `length`, a strict
/// comparison, `typeof`, `!`, or the test of `&&` or `?:`. A loose
/// comparison is a use: it may call the constructor's `valueOf` or
/// `toString` (§7.2.15), which can hand it on. A read off a class
/// instance (its class) or a primitive (its wrapper) is not one.
/// Reads `skip` names are left out. False at once when the program spells no `constructor` key
/// (`census.constructor_key`).
///
/// The walk counts the reads and the harmless uses of one and compares
/// the two, which holds while each read has one parent: a read whose
/// parent is a statement is never a harmless use.
pub(crate) fn constructor_reaches_code(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    skip: impl Fn(ExprId) -> bool,
) -> bool {
    if !ast.census.constructor_key {
        return false;
    }
    let read = |id: ExprId| !skip(id) && reads_fn_constructor(ast, types, ast.get_expr(id));
    let (mut reads, mut harmless) = (0usize, 0usize);
    for i in 0..ast.exprs.len() {
        let id = ExprId(i as u32);
        if read(id) {
            reads += 1;
        }
        if !skip(id) {
            let (a, b) = harmless_operands(ast.get_expr(id));
            harmless += usize::from(a.is_some_and(read)) + usize::from(b.is_some_and(read));
        }
    }
    reads > harmless
}

/// `x.constructor`, `x?.constructor` or `x["constructor"]` on an `x`
/// that may be a function.
fn reads_fn_constructor(ast: &Ast, types: &HashMap<ExprId, Type>, e: &Expr) -> bool {
    let obj = match e {
        Expr::Member { obj, name } | Expr::OptChain { obj, name } if name == "constructor" => obj,
        Expr::Index { obj, index } | Expr::OptIndex { obj, index } if matches!(ast.get_expr(*index), Expr::String(s) if *s == "constructor") => {
            obj
        }
        _ => return false,
    };
    types.get(obj).is_none_or(may_be_function)
}

/// The operands `e` uses without letting the value go anywhere.
fn harmless_operands(e: &Expr) -> (Option<ExprId>, Option<ExprId>) {
    match e {
        Expr::Member { obj, name } | Expr::OptChain { obj, name }
            if name == "name" || name == "length" =>
        {
            (Some(*obj), None)
        }
        Expr::TypeOf { expr }
        | Expr::Unary {
            op: UnaryOp::Not,
            expr,
        } => (Some(*expr), None),
        Expr::BinOp {
            op: BinOp::Eq | BinOp::Neq,
            left,
            right,
        } => (Some(*left), Some(*right)),
        // a constructor is truthy, so `&&` never answers it
        Expr::BinOp {
            op: BinOp::LAnd,
            left,
            ..
        } => (Some(*left), None),
        Expr::Ternary { cond, .. } => (Some(*cond), None),
        _ => (None, None),
    }
}

/// A value of this type may be a function object.
fn may_be_function(t: &Type) -> bool {
    match t {
        Type::Nullable(inner, _) => may_be_function(inner),
        Type::Union(ts) => ts.iter().any(may_be_function),
        Type::Number
        | Type::String
        | Type::Boolean
        | Type::BigInt
        | Type::Symbol
        | Type::Null
        | Type::Undefined
        | Type::Void
        | Type::Never
        | Type::Literal(_)
        | Type::Array(_)
        | Type::Struct(_)
        | Type::ClassRef(_)
        | Type::Map(..)
        | Type::Set
        | Type::MapIter(_)
        | Type::ArrIter
        | Type::WeakRef
        | Type::WeakMap
        | Type::WeakSet
        | Type::Dict(..)
        | Type::RegExp
        | Type::Date
        | Type::Promise(_) => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests;

//! The `init` of `new URLSearchParams(init)` that is not a string.
//!
//! The constructor's parameter stays `string`: a union of the four
//! forms the interface takes would be lowered through the dynamic
//! `any` lane. The checker records an argument of one of the other
//! three forms and the hand-over rewrites it into the string whose
//! name-value list is the same, the serialization of the list, which
//! the constructor parses back unchanged:
//!
//! - another `URLSearchParams` `p` becomes `p.toString()`;
//! - a `string[][]` becomes the pairs kernel's answer, which raises
//!   the interface's `TypeError` for an element that is not a pair;
//! - an object whose members are all strings (an object literal, or a
//!   variable holding one) becomes the members encoded and joined, in
//!   the order its own properties enumerate: array indexes first,
//!   ascending, then the others as they were declared.
//!
//! Any other argument keeps the checker's type error.

use std::collections::HashMap;

use super::super::{Ast, BinOp, Expr, ExprId, PropKey};
use crate::check::Type;
use crate::ssa_lower_call_class_synth::url as kernels;

/// Which of the three forms an argument is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Init {
    Params,
    Pairs,
    Record,
}

/// The form of the argument `arg`, of type `ty`, when it is one.
pub(super) fn form(ast: &Ast, arg: ExprId, ty: &Type) -> Option<Init> {
    match ty {
        Type::ClassRef(c) if c == super::url::PARAMS => Some(Init::Params),
        Type::Array(inner) if matches!(&**inner, Type::Array(s) if **s == Type::String) => {
            Some(Init::Pairs)
        }
        Type::Struct(fields)
            if fields.optional().is_empty()
                && fields.iter().all(|(_, t)| *t == Type::String)
                && record_shape(ast, arg, fields.len()) =>
        {
            Some(Init::Record)
        }
        _ => None,
    }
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
        Init::Record => {
            let keys: Vec<PropKey> = match types.get(&arg) {
                Some(Type::Struct(fields)) => fields.iter().map(|(k, _)| k.clone()).collect(),
                _ => Vec::new(),
            };
            let values = record_values(ast, arg, keys);
            let mut out: Option<ExprId> = None;
            for (key, value) in values {
                // a member read made for a variable, typed as its member is
                types.entry(value).or_insert(Type::String);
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

/// Whether the record `arg` is an object literal with `members`
/// members, one for each of its type's, or a variable.
fn record_shape(ast: &Ast, arg: ExprId, members: usize) -> bool {
    match ast.get_expr(arg) {
        Expr::ObjectLit { fields } => fields.len() == members,
        Expr::Ident(_) => true,
        _ => false,
    }
}

/// The member values of the record `arg` in enumeration order, given
/// its type's member names `keys`: the literal's own member expressions,
/// or reads of a variable's members.
fn record_values(ast: &mut Ast, arg: ExprId, mut keys: Vec<PropKey>) -> Vec<(PropKey, ExprId)> {
    // array indexes enumerate first, in ascending order (§10.1.11.1)
    keys.sort_by_key(|k| index_of(k).map_or((1, 0), |i| (0, i)));
    match ast.get_expr(arg).clone() {
        Expr::ObjectLit { fields } => (keys.into_iter())
            .filter_map(|k| {
                let (_, v) = fields.iter().find(|(n, _)| *n == k)?;
                Some((k, *v))
            })
            .collect(),
        _ => (keys.into_iter())
            .map(|k| {
                let name = k.to_string_lossy_owned();
                (k, ast.add_expr(Expr::Member { obj: arg, name }))
            })
            .collect(),
    }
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

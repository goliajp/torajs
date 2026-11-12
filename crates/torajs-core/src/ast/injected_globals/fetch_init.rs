//! The `init` of a direct `fetch` call written as an object literal
//! whose members the typed request helper takes: the hand-over rewrites
//! `fetch(u, { method, headers, body, … })` into a call of [`WITH`] with
//! the members as positional arguments, so the request is built without
//! the dynamic lane. Every other `init` goes to the helper that takes
//! `any` ([`super::fetch_direct`]).
//!
//! A literal is taken when
//! - each key is a `RequestInit` member, once, and the literal's type
//!   names exactly its keys (a spread or an accessor is stored under a
//!   key no member is named);
//! - `method` and `body` are strings;
//! - `headers` is an object literal whose members are all strings and
//!   enumerate in the order they are written (array indexes first,
//!   ascending, no key twice), which is the order the record
//!   conversion appends them in;
//! - `redirect` is the literal `"follow"` and `signal` is `null` or
//!   `undefined`, the values the request kernel supports;
//! - each member the helper does not read is a literal, so leaving its
//!   value out drops no evaluation;
//! - the values that are not literals appear in the order the helper
//!   takes them (method, the header values, body), so passing them
//!   positionally evaluates them in the order the literal does.
//!
//! The members are read off values already converted to strings, so
//! WebIDL's member read order (lexicographic) has nothing to observe.

use std::collections::HashMap;

use super::super::{Ast, Expr, ExprId, PropKey};
use super::url_init::literal_in_order;
use crate::check::Type;

/// The typed helper a literal `init` is handed to.
pub(crate) const WITH: &str = "__fetch_with";

/// The members of `RequestInit` (Fetch §5.4) the helper reads.
const READ: [&str; 5] = ["method", "headers", "body", "redirect", "signal"];

/// The members of `RequestInit` a server-side request has no use for.
const UNREAD: [&str; 10] = [
    "mode",
    "cache",
    "credentials",
    "integrity",
    "keepalive",
    "priority",
    "referrer",
    "referrerPolicy",
    "window",
    "duplex",
];

/// Some direct call of `fetch` has an object literal as its `init`: the
/// program gets [`WITH`]. Asked before any type is known.
pub(super) fn literal_call(ast: &Ast, args: &[ExprId]) -> bool {
    matches!(args, [input, init]
        if !matches!(ast.get_expr(*input), Expr::Spread { .. })
            && matches!(ast.get_expr(*init), Expr::ObjectLit { .. }))
}

fn key_is(key: &PropKey, name: &str) -> bool {
    key.as_wtf8().as_str() == Some(name)
}

fn constant(ast: &Ast, e: ExprId) -> bool {
    match ast.get_expr(e) {
        Expr::String(_) | Expr::Number(_) | Expr::Bool(_) | Expr::Null => true,
        Expr::Ident(n) => n == "undefined",
        _ => false,
    }
}

/// The object literal `e`, of the type `types` has for it, whose keys
/// that type names exactly, each member typed as `member` asks.
fn literal<'a>(
    ast: &'a Ast,
    types: &HashMap<ExprId, Type>,
    e: ExprId,
    member: impl Fn(&Type) -> bool,
) -> Option<&'a [(PropKey, ExprId)]> {
    let Expr::ObjectLit { fields } = ast.get_expr(e) else {
        return None;
    };
    let Some(Type::Struct(ty)) = types.get(&e) else {
        return None;
    };
    let ok = ty.optional().is_empty()
        && ty.iter().all(|(_, t)| member(t))
        && literal_in_order(ast, e, ty.iter().map(|(n, _)| n));
    ok.then_some(fields.as_slice())
}

/// The `init` literal `init` is one the helper takes (see the module
/// doc).
pub(crate) fn typed(ast: &Ast, types: &HashMap<ExprId, Type>, init: ExprId) -> bool {
    let Some(fields) = literal(ast, types, init, |_| true) else {
        return false;
    };
    // the rank of each value that is not a literal, in the helper's order
    let mut ranks: Vec<usize> = Vec::new();
    let string = |e: &ExprId| types.get(e) == Some(&Type::String);
    for (key, value) in fields {
        let v = *value;
        let ok = if key_is(key, "method") {
            ranks.push(0);
            string(&v)
        } else if key_is(key, "body") {
            ranks.push(2);
            string(&v)
        } else if key_is(key, "headers") {
            match literal(ast, types, v, |t| *t == Type::String) {
                Some(headers) => {
                    ranks.extend(headers.iter().map(|_| 1));
                    true
                }
                None => false,
            }
        } else if key_is(key, "redirect") {
            matches!(ast.get_expr(v), Expr::String(s) if s.as_wtf8().as_str() == Some("follow"))
        } else if key_is(key, "signal") {
            matches!(ast.get_expr(v), Expr::Null)
                || matches!(ast.get_expr(v), Expr::Ident(n) if n == "undefined")
        } else {
            UNREAD.iter().any(|m| key_is(key, m)) && constant(ast, v)
        };
        if !ok {
            return false;
        }
    }
    let values = fields.iter().flat_map(|(key, v)| {
        if key_is(key, "headers") {
            let Expr::ObjectLit { fields } = ast.get_expr(*v) else {
                unreachable!("a typed headers member is an object literal");
            };
            fields.iter().map(|(_, v)| *v).collect()
        } else if READ[..3].iter().any(|m| key_is(key, m)) {
            vec![*v]
        } else {
            Vec::new()
        }
    });
    // the values a literal does not stand for, with their ranks
    let ranked: Vec<usize> = values
        .zip(ranks)
        .filter(|(v, _)| !constant(ast, *v))
        .map(|(_, r)| r)
        .collect();
    ranked.is_sorted()
}

/// The call `__fetch_with(input, method, names, values, body, hasBody)`
/// the literal `init` reads as, typed in `types`; `ret` is what the call
/// answers.
pub(crate) fn rewrite(
    ast: &mut Ast,
    types: &mut HashMap<ExprId, Type>,
    input: ExprId,
    init: ExprId,
    ret: Type,
) -> Expr {
    let Expr::ObjectLit { fields } = ast.get_expr(init).clone() else {
        unreachable!("a typed init is an object literal");
    };
    let member = |name: &str| fields.iter().find(|(k, _)| key_is(k, name)).map(|f| f.1);
    let mut string = |ast: &mut Ast, s: &str| {
        let e = ast.add_expr(Expr::String(s.into()));
        types.insert(e, Type::String);
        e
    };
    let method = member("method").unwrap_or_else(|| string(ast, "GET"));
    let (mut names, mut values) = (Vec::new(), Vec::new());
    if let Some(h) = member("headers") {
        let Expr::ObjectLit { fields } = ast.get_expr(h).clone() else {
            unreachable!("a typed headers member is an object literal");
        };
        for (k, v) in fields {
            let name = ast.add_expr(Expr::String(k.as_wtf8().to_owned()));
            names.push(name);
            values.push(v);
        }
    }
    let has_body = member("body").is_some();
    let body = member("body").unwrap_or_else(|| string(ast, ""));
    let mut array = |ast: &mut Ast, items: Vec<ExprId>| {
        for &e in &items {
            types.insert(e, Type::String);
        }
        let e = ast.add_expr(Expr::Array(items));
        types.insert(e, Type::Array(Box::new(Type::String)));
        e
    };
    let names = array(ast, names);
    let values = array(ast, values);
    let flag = ast.add_expr(Expr::Bool(has_body));
    types.insert(flag, Type::Boolean);
    let callee = ast.add_expr(Expr::Ident(WITH.to_string()));
    let params = vec![
        Type::String,
        Type::String,
        Type::Array(Box::new(Type::String)),
        Type::Array(Box::new(Type::String)),
        Type::String,
        Type::Boolean,
    ];
    types.insert(callee, Type::Function(params, Box::new(ret)));
    let args = vec![input, method, names, values, body, flag];
    Expr::Call { callee, args }
}

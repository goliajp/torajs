//! Whether a binding's initializer has a single literal type, and
//! which, as tsc's declaration emit (`--strict`) decides it. A `const`
//! keeps such a type (`const x = 1` is `1`, `const c2 = c1` is `1` when
//! `c1` is, `` const t = `a${1}` `` is `"a1"`, `const l = 0 || 2` is
//! `2`), while a union of literals widens (`const z = c ? 1 : 2` is
//! `number`). Where the checker's types cannot tell whether tsc's
//! would be one literal, the answer is unknown, and the binding prints
//! no type rather than a guess.

use std::collections::HashMap;

use crate::ast::type_ann::literal::Lit;
use crate::ast::type_ann::marker;
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt, UnaryOp};
use crate::check::Type;

use super::{DocTypes, render};

/// What a top-level name is bound to.
pub(super) enum Top {
    /// a `const` without a type annotation, and its initializer
    Const(ExprId),
    Other,
}

/// The names an initializer or a returned expression reads: a
/// function's parameters and the bindings at the top of its body, or
/// none but the file's top-level ones.
pub(super) struct Scope<'a> {
    locals: HashMap<String, Top>,
    params: &'a [Param],
}

impl<'a> Scope<'a> {
    pub(super) fn top() -> Self {
        Scope {
            locals: HashMap::new(),
            params: &[],
        }
    }

    /// The scope of a function's `body`, which shadows the file's for
    /// the names it declares at its top and its parameters `params`.
    pub(super) fn of_fn(params: &'a [Param], body: &[Stmt]) -> Self {
        let mut locals = tops(body);
        for p in params {
            locals.insert(p.name.clone(), Top::Other);
        }
        Scope { locals, params }
    }
}

/// The bindings `stmts` declare at their top.
pub(super) fn tops(stmts: &[Stmt]) -> HashMap<String, Top> {
    let mut out = HashMap::new();
    let mut stack: Vec<&Stmt> = stmts.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::LetDecl {
                name,
                init,
                mutable,
                is_var,
                type_ann,
            } => {
                let top = if !mutable && !is_var && type_ann.is_none() {
                    Top::Const(*init)
                } else {
                    Top::Other
                };
                out.insert(name.clone(), top);
            }
            Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
                out.insert(name.clone(), Top::Other);
            }
            Stmt::ExportDecl { inner: Some(i), .. } => stack.push(i),
            Stmt::Multi(list) => stack.extend(list.iter()),
            _ => {}
        }
    }
    out
}

/// A value whose type is that value's literal type.
#[derive(Clone, PartialEq)]
pub(super) enum Val {
    Num(f64),
    Str(String),
    Bool(bool),
    /// the decimal digits with their sign, `None` for a literal in
    /// another radix; and whether it is zero
    BigInt(Option<String>, bool),
    Null,
    Undefined,
}

pub(super) enum Fresh {
    /// a single literal type, which a `const` keeps
    Lit(Val),
    /// a type that is no single literal; a binding has the checker's
    /// type, widened
    Wide,
    /// a type the checker's types cannot tell
    Unknown,
}

impl Val {
    fn truthy(&self) -> bool {
        match self {
            Val::Num(n) => *n != 0.0 && !n.is_nan(),
            Val::Str(s) => !s.is_empty(),
            Val::Bool(b) => *b,
            Val::BigInt(_, zero) => !zero,
            Val::Null | Val::Undefined => false,
        }
    }

    /// The literal type as tsc spells it; `None` for one tsc spells
    /// as a type the checker's rendering gives (`null`, `undefined`)
    /// and for a bigint in another radix, which would need converting.
    pub(super) fn spelled(&self) -> Option<String> {
        match self {
            Val::Num(n) if n.is_finite() => Some(js_number(*n)),
            Val::Str(s) => Some(render::quoted(s)),
            Val::Bool(b) => Some(b.to_string()),
            Val::BigInt(Some(d), _) => Some(format!("{d}n")),
            _ => None,
        }
    }

    fn ty(&self) -> Type {
        match self {
            Val::Num(n) => Type::Literal(Lit::Num(*n)),
            Val::Str(s) => Type::Literal(Lit::Str(s.as_str().into())),
            Val::Bool(b) => Type::Literal(Lit::Bool(*b)),
            Val::BigInt(..) => Type::BigInt,
            Val::Null => Type::Null,
            Val::Undefined => Type::Undefined,
        }
    }
}

/// ToString of a number (§6.1.6.1.20), where `-0` is `"0"`.
fn js_number(n: f64) -> String {
    if n == 0.0 {
        "0".to_string()
    } else {
        render::number(n)
    }
}

fn bigint(digits: &str, radix: u32, neg: bool) -> Val {
    let zero = digits.bytes().all(|b| b == b'0');
    let text = (radix == 10).then(|| {
        let d = digits.trim_start_matches('0');
        match (d.is_empty(), neg) {
            (true, _) => "0".to_string(),
            (false, true) => format!("-{d}"),
            (false, false) => d.to_string(),
        }
    });
    Val::BigInt(text, zero)
}

#[derive(Clone, Copy)]
enum Logic {
    Or,
    And,
    Nullish,
}

/// Nested `const` reads followed before giving up.
const MAX_DEPTH: u32 = 32;

impl DocTypes {
    /// The single literal type of `eid`, read in `sc`.
    pub(super) fn fresh(&self, ast: &Ast, eid: ExprId, sc: &Scope, depth: u32) -> Fresh {
        if depth > MAX_DEPTH {
            return Fresh::Unknown;
        }
        let f = |e: ExprId| self.fresh(ast, e, sc, depth + 1);
        match ast.get_expr(eid) {
            Expr::Number(n) => Fresh::Lit(Val::Num(*n)),
            Expr::String(s) => Fresh::Lit(Val::Str(s.to_string_lossy().into_owned())),
            Expr::Bool(b) => Fresh::Lit(Val::Bool(*b)),
            Expr::BigInt { digits, radix } => Fresh::Lit(bigint(digits, *radix, false)),
            Expr::Null => Fresh::Lit(Val::Null),
            Expr::Ident(n) => match (sc.locals.get(n), self.tops.get(n)) {
                (Some(Top::Const(init)), _) => f(*init),
                (Some(Top::Other), _) | (None, Some(Top::Other)) => Fresh::Wide,
                (None, Some(Top::Const(init))) => self.fresh(ast, *init, &Scope::top(), depth + 1),
                (None, None) if n == "undefined" => Fresh::Lit(Val::Undefined),
                (None, None) => Fresh::Wide,
            },
            // tsc folds a sign only into a literal written after it
            Expr::Unary {
                op: op @ (UnaryOp::Neg | UnaryOp::Plus),
                expr,
            } => match (op, ast.get_expr(*expr)) {
                (UnaryOp::Neg, Expr::Number(n)) => Fresh::Lit(Val::Num(-*n)),
                (UnaryOp::Plus, Expr::Number(n)) => Fresh::Lit(Val::Num(*n)),
                (UnaryOp::Neg, Expr::BigInt { digits, radix }) => {
                    Fresh::Lit(bigint(digits, *radix, true))
                }
                _ => Fresh::Wide,
            },
            Expr::Unary {
                op: UnaryOp::Not,
                expr,
            } => match f(*expr) {
                Fresh::Lit(v) => Fresh::Lit(Val::Bool(!v.truthy())),
                Fresh::Unknown => Fresh::Unknown,
                Fresh::Wide => match self.wide_type(ast, *expr, sc) {
                    Some(Type::Null | Type::Undefined) => Fresh::Lit(Val::Bool(true)),
                    Some(_) => Fresh::Wide,
                    None => Fresh::Unknown,
                },
            },
            Expr::BinOp {
                op: BinOp::LOr,
                left,
                right,
            } => self.logical(ast, Logic::Or, (*left, *right), sc, depth),
            Expr::BinOp {
                op: BinOp::LAnd,
                left,
                right,
            } => self.logical(ast, Logic::And, (*left, *right), sc, depth),
            Expr::Nullish { lhs, rhs } => {
                self.logical(ast, Logic::Nullish, (*lhs, *rhs), sc, depth)
            }
            Expr::BinOp { .. } | Expr::Call { .. } => match template_parts(ast, eid) {
                Some(parts) => self.template(ast, &parts, sc, depth),
                None => Fresh::Wide,
            },
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => match (f(*then_branch), f(*else_branch)) {
                (Fresh::Unknown, _) | (_, Fresh::Unknown) => Fresh::Unknown,
                (Fresh::Lit(a), Fresh::Lit(b)) if a == b => Fresh::Lit(a),
                _ => Fresh::Wide,
            },
            Expr::Sequence { right, .. } => f(*right),
            Expr::As { expr, ty_ann } if marker::is_nonnull(ty_ann) => f(*expr),
            // a union of string literals the checker keeps as `string`
            Expr::TypeOf { .. } => Fresh::Unknown,
            _ => Fresh::Wide,
        }
    }

    /// `left op right`, `op` one of `||`, `&&` and `??`, whose type
    /// tsc narrows by what the left side's type says of its value.
    fn logical(
        &self,
        ast: &Ast,
        op: Logic,
        (left, right): (ExprId, ExprId),
        sc: &Scope,
        depth: u32,
    ) -> Fresh {
        let rhs = || self.fresh(ast, right, sc, depth + 1);
        let wide_unless_unknown = || match rhs() {
            Fresh::Unknown => Fresh::Unknown,
            _ => Fresh::Wide,
        };
        let v = match self.fresh(ast, left, sc, depth + 1) {
            Fresh::Unknown => return Fresh::Unknown,
            Fresh::Lit(v) => v,
            Fresh::Wide => {
                let Some(t) = self.wide_type(ast, left, sc) else {
                    return Fresh::Unknown;
                };
                let primitive = |t: &Type| matches!(t, Type::Number | Type::String | Type::BigInt);
                return match (op, &t) {
                    (Logic::And, Type::Null | Type::Undefined) => Fresh::Wide,
                    (_, Type::Null | Type::Undefined) => rhs(),
                    // the left side's own type stays in the union
                    (Logic::Or, t) if primitive(t) => wide_unless_unknown(),
                    (Logic::Or | Logic::Nullish, Type::Nullable(b, _)) if primitive(b) => {
                        wide_unless_unknown()
                    }
                    // never nullish: the left side's type
                    (Logic::Nullish, t) if primitive(t) || *t == Type::Boolean => Fresh::Wide,
                    (
                        _,
                        Type::Union(_)
                        | Type::Nullable(..)
                        | Type::Boolean
                        | Type::Number
                        | Type::String
                        | Type::BigInt
                        | Type::Any
                        | Type::Void
                        | Type::Never
                        | Type::TypeVar(_)
                        | Type::Literal(_),
                    ) => Fresh::Unknown,
                    // an object is never falsy nor nullish
                    (Logic::And, _) => rhs(),
                    _ => Fresh::Wide,
                };
            }
        };
        let take_right = match op {
            Logic::Or => !v.truthy(),
            Logic::And => v.truthy(),
            Logic::Nullish => matches!(v, Val::Null | Val::Undefined),
        };
        if take_right { rhs() } else { Fresh::Lit(v) }
    }

    /// A template literal of the parts `parts`: a string literal when
    /// every substitution is a string or number literal.
    fn template(&self, ast: &Ast, parts: &[ExprId], sc: &Scope, depth: u32) -> Fresh {
        let mut text = String::new();
        let mut unknown = false;
        for &p in parts {
            match ast.get_expr(p) {
                Expr::String(s) => text.push_str(&s.to_string_lossy()),
                Expr::Call { args, .. } if args.len() == 1 => {
                    match self.fresh(ast, args[0], sc, depth + 1) {
                        Fresh::Lit(Val::Num(n)) => text.push_str(&js_number(n)),
                        Fresh::Lit(Val::Str(s)) => text.push_str(&s),
                        Fresh::Unknown => unknown = true,
                        // tsc gives a template with a boolean, bigint,
                        // null or undefined substitution `string`
                        Fresh::Lit(_) | Fresh::Wide => return Fresh::Wide,
                    }
                }
                _ => unknown = true,
            }
        }
        if unknown {
            Fresh::Unknown
        } else {
            Fresh::Lit(Val::Str(text))
        }
    }

    /// The checker's type of `eid`, its literals widened; `None` when
    /// it has none or `eid` reads an unseen value.
    fn wide_type(&self, ast: &Ast, eid: ExprId, sc: &Scope) -> Option<Type> {
        Some(self.of_expr(ast, eid, sc.params)?.erase_literals())
    }

    /// The literal types `eid` can give, when it is an expression of
    /// one literal type or a conditional whose arms are, at any depth
    /// and through the `const`s it reads: tsc's union of them (`c ? 1 :
    /// "a"` is `1 | "a"`).
    pub(super) fn arms(&self, ast: &Ast, eid: ExprId, sc: &Scope) -> Option<Vec<Type>> {
        let top = Scope::top();
        let mut out = Vec::new();
        let mut stack = vec![(eid, sc)];
        let mut steps = 0;
        while let Some((e, sc)) = stack.pop() {
            steps += 1;
            if steps > 2 * MAX_DEPTH {
                return None;
            }
            match ast.get_expr(e) {
                Expr::Ternary {
                    then_branch,
                    else_branch,
                    ..
                } => stack.extend([(*else_branch, sc), (*then_branch, sc)]),
                Expr::Ident(n) => match (sc.locals.get(n), self.tops.get(n)) {
                    (Some(Top::Const(init)), _) => stack.push((*init, sc)),
                    (None, Some(Top::Const(init))) => stack.push((*init, &top)),
                    _ => match self.fresh(ast, e, sc, 0) {
                        Fresh::Lit(v) => out.push(v.ty()),
                        _ => return None,
                    },
                },
                _ => match self.fresh(ast, e, sc, 0) {
                    Fresh::Lit(v) => out.push(v.ty()),
                    _ => return None,
                },
            }
        }
        Some(out)
    }
}

/// The parts of the template literal `eid` was parsed from, in order:
/// the parser makes one a left-leaning `+` chain of its non-empty
/// strings and a synthesized `String(…)` call per substitution. `None`
/// for any other expression, a `+` of strings alone included.
fn template_parts(ast: &Ast, eid: ExprId) -> Option<Vec<ExprId>> {
    let is_sub = |e: ExprId| match ast.get_expr(e) {
        Expr::Call { callee, args } => args.len() == 1 && ast.template_str_calls.contains(callee),
        _ => false,
    };
    let is_part = |e: ExprId| is_sub(e) || matches!(ast.get_expr(e), Expr::String(_));
    let mut parts = Vec::new();
    let mut cur = eid;
    loop {
        match ast.get_expr(cur) {
            Expr::BinOp {
                op: BinOp::Add,
                left,
                right,
            } if is_part(*right) => {
                parts.push(*right);
                cur = *left;
            }
            _ if is_part(cur) => {
                parts.push(cur);
                break;
            }
            _ => return None,
        }
    }
    if !parts.iter().any(|&p| is_sub(p)) {
        return None;
    }
    parts.reverse();
    Some(parts)
}

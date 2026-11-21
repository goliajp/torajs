//! Whether the `any` a value hides under a typed field comes from a
//! source written in the body being checked: the value is a `const`
//! (or a `let` the body never reassigns) whose own annotation spells
//! `any`, or that holds an object literal whose field is an `as any`
//! cast, a binding annotated `any`, or a binding the same body gives an
//! expando property through `(x as any).k = …`. Only such a value is refused for now; one whose
//! `any` is known from types alone (a call's result, a parameter, a
//! binding of another function or module) keeps the earlier admission.

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check::{Checker, Type};

/// Bindings followed from one value before the walk stops answering.
const HOPS: u8 = 8;

/// Is the `any` that `value`, typed `from`, hides under `to` written
/// in the body being checked?
pub(crate) fn shown(
    checker: &Checker,
    ast: &Ast,
    to: &Type,
    (value, from): (ExprId, &Type),
) -> bool {
    let Some(body) = frame(checker, ast) else {
        return false;
    };
    let f = Frame { checker, ast, body };
    f.hidden(value, to, from, HOPS)
}

/// The statements of the body being checked: the declared function
/// the checker is in, or the script.
fn frame<'a>(checker: &Checker, ast: &'a Ast) -> Option<&'a [Stmt]> {
    let Some(owner) = checker.ret_owner.as_deref() else {
        return Some(&ast.stmts);
    };
    // a specialization `f$$_<args>` is checked under its own name
    let base = owner.split("$$").next().unwrap_or(owner);
    fn_body(&ast.stmts, base)
}

fn fn_body<'a>(stmts: &'a [Stmt], name: &str) -> Option<&'a [Stmt]> {
    stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name: n, body, .. } if n == name => Some(body.as_slice()),
        Stmt::FnDecl { body, .. } => fn_body(body, name),
        _ => None,
    })
}

struct Frame<'a> {
    checker: &'a Checker,
    ast: &'a Ast,
    body: &'a [Stmt],
}

impl Frame<'_> {
    fn hidden(&self, value: ExprId, to: &Type, from: &Type, hops: u8) -> bool {
        match (to, from) {
            (Type::Any, _) | (Type::ClassRef(_), Type::Any) => false,
            (_, Type::Any) => self.any_written(value, hops),
            (Type::Nullable(t, _), f) => self.hidden(value, t, f, hops),
            (Type::Struct(tf), Type::Struct(_)) => match self.ast.get_expr(value) {
                Expr::Ident(n) if hops > 0 => self.held(n).is_some_and(|(ann, init)| {
                    ann.is_some_and(|a| names_any(a)) || self.hidden(init, to, from, hops - 1)
                }),
                Expr::ObjectLit { fields } => fields.iter().any(|(k, v)| {
                    let Some((_, tt)) = tf.iter().find(|(n, _)| n == k) else {
                        return false;
                    };
                    (self.checker.expr_types.get(v)).is_some_and(|vt| self.hidden(*v, tt, vt, hops))
                }),
                _ => false,
            },
            _ => false,
        }
    }

    /// Is `value` written as `any` here: an `as any` cast, or a binding
    /// of this body annotated `any`, initialized so, or given an
    /// expando property?
    fn any_written(&self, value: ExprId, hops: u8) -> bool {
        match self.ast.get_expr(value) {
            Expr::As { ty_ann, .. } => kw::is_any(ty_ann),
            Expr::Ident(n) if hops > 0 => {
                let Some((ann, init)) = self.decl(n) else {
                    return false;
                };
                ann.is_some_and(|a| kw::is_any(a))
                    || self.any_written(init, hops - 1)
                    || self.writes(|e| self.expando_of(e, n))
            }
            _ => false,
        }
    }

    /// The annotation and initializer of `n`, declared once in this
    /// body and never reassigned.
    fn held(&self, n: &str) -> Option<(Option<&String>, ExprId)> {
        let (ann, init) = self.decl(n)?;
        let reassigned = self.writes(
            |e| matches!(self.ast.get_expr(e), Expr::Assign { target, .. } if self.is_name(*target, n)),
        );
        (!reassigned).then_some((ann, init))
    }

    /// The annotation and initializer of `n` when this body declares
    /// it exactly once.
    fn decl(&self, n: &str) -> Option<(Option<&String>, ExprId)> {
        let mut found = Vec::new();
        each_stmt(self.body, &mut |s| {
            if let Stmt::LetDecl {
                name,
                type_ann,
                init,
                ..
            } = s
                && name == n
            {
                found.push((type_ann.as_ref(), *init));
            }
        });
        (found.len() == 1).then(|| found[0])
    }

    /// `(n as any).k = …` or `(n as any)[k] = …`.
    fn expando_of(&self, e: ExprId, n: &str) -> bool {
        let Expr::Assign { target, .. } = self.ast.get_expr(e) else {
            return false;
        };
        let (Expr::Member { obj, .. } | Expr::Index { obj, .. }) = self.ast.get_expr(*target)
        else {
            return false;
        };
        matches!(self.ast.get_expr(*obj), Expr::As { expr, ty_ann }
            if kw::is_any(ty_ann) && self.is_name(*expr, n))
    }

    fn is_name(&self, e: ExprId, n: &str) -> bool {
        matches!(self.ast.get_expr(e), Expr::Ident(m) if m == n)
    }

    /// Does any expression this body evaluates in its own frame satisfy
    /// `hit`?
    fn writes(&self, hit: impl Fn(ExprId) -> bool) -> bool {
        let mut any = false;
        let mut stack = Vec::new();
        for s in self.body {
            visit_stmt_exprs(s, &mut |e| stack.push(e));
        }
        while let Some(e) = stack.pop() {
            if hit(e) {
                any = true;
                break;
            }
            visit_expr_children(self.ast, e, &mut |c| stack.push(c));
        }
        any
    }
}

/// Does the annotation text spell `any` as one of its type names?
fn names_any(ann: &str) -> bool {
    (ann.split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$' || c == '%')))
        .any(kw::is_any)
}

/// Every statement of `stmts` in its own frame, nested ones included;
/// declaration bodies are other frames.
fn each_stmt<'a>(stmts: &'a [Stmt], f: &mut impl FnMut(&'a Stmt)) {
    for s in stmts {
        f(s);
        match s {
            Stmt::Block(b) | Stmt::Multi(b) => each_stmt(b, f),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                each_stmt(std::slice::from_ref(then_branch), f);
                if let Some(e) = else_branch {
                    each_stmt(std::slice::from_ref(e), f);
                }
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::ForOf { body, .. }
            | Stmt::ForOfSplitIter { body, .. }
            | Stmt::Labeled { body, .. } => each_stmt(std::slice::from_ref(body), f),
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    each_stmt(std::slice::from_ref(i), f);
                }
                each_stmt(std::slice::from_ref(body), f);
            }
            Stmt::Try {
                body,
                catch_body,
                finally_body,
                ..
            } => {
                each_stmt(body, f);
                each_stmt(catch_body, f);
                if let Some(fin) = finally_body {
                    each_stmt(fin, f);
                }
            }
            Stmt::Switch { cases, default, .. } => {
                for c in cases {
                    each_stmt(&c.body, f);
                }
                if let Some(d) = default {
                    each_stmt(d, f);
                }
            }
            Stmt::ExportDecl { inner: Some(i), .. } => each_stmt(std::slice::from_ref(i), f),
            _ => {}
        }
    }
}

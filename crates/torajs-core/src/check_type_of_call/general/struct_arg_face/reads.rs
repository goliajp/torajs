//! Does a callee only READ through its struct parameter?
//!
//! A clone whose parameter is spelled as the argument's struct (wider,
//! reordered, or with an `any` field) reads that layout, which is right
//! for every member read.
//! It is wrong the moment the value itself, or a struct-valued member
//! of it, reaches a slot typed by the declared face: a push into a
//! `{ b: { k: number } }[]`, a return through the declared type, a
//! binding, a closure. Such a slot reads the narrower layout and finds
//! another field's bits there. So the clone lane takes a callee only
//! when every use of the parameter is a member read that ends in a
//! value carrying no layout (a number, a string, a boolean, `any`), or
//! a struct-valued read (the parameter itself included) used only as a
//! method callee, an operand or a member write target. A body that
//! does anything else is not cloned.

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::desugar_with::walk::stmt_children_ref;
use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt};
use crate::check::Type;

/// Every use of `param` in `body` is a read the clone serves, with
/// `face` the type the clone spells the parameter in.
pub(super) fn reads_only(ast: &Ast, body: &[Stmt], param: &str, face: &Type) -> bool {
    let scan = Scan { ast, param, face };
    body.iter().all(|s| scan.stmt(s))
}

struct Scan<'a> {
    ast: &'a Ast,
    param: &'a str,
    face: &'a Type,
}

impl Scan<'_> {
    fn stmt(&self, s: &Stmt) -> bool {
        // a nested declaration is its own scope this walk does not enter
        if matches!(s, Stmt::FnDecl { .. } | Stmt::ClassDecl { .. }) {
            return false;
        }
        let mut ok = true;
        visit_stmt_exprs(s, &mut |e| ok &= self.expr(e, false));
        ok && stmt_children_ref(s).into_iter().all(|c| self.stmt(c))
    }

    /// `operand`: the value at `e` is consumed where it stands (a callee,
    /// an operand, a write target), not handed on.
    fn expr(&self, e: ExprId, operand: bool) -> bool {
        if let Some(path) = self.path(e) {
            return path.is_some_and(|t| operand || layout_free(&t));
        }
        match self.ast.get_expr(e) {
            Expr::ArrowFn { body, .. } => !body.iter().any(|s| self.mentions(s)),
            Expr::Closure { captures, .. } => !captures.iter().any(|c| c == self.param),
            Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                self.expr(*callee, true) && args.iter().all(|a| self.expr(*a, false))
            }
            Expr::Assign { target, value } => {
                !matches!(self.ast.get_expr(*target), Expr::Ident(n) if n == self.param)
                    && self.expr(*target, true)
                    && self.expr(*value, false)
            }
            // `o || d` / `o && o` evaluate to an operand itself
            Expr::BinOp {
                op: BinOp::LAnd | BinOp::LOr,
                left,
                right,
            } => self.expr(*left, false) && self.expr(*right, false),
            Expr::BinOp { left, right, .. } => self.expr(*left, true) && self.expr(*right, true),
            Expr::Unary { expr, .. }
            | Expr::TypeOf { expr }
            | Expr::PostIncr { target: expr, .. } => self.expr(*expr, true),
            _ => {
                let mut ok = true;
                visit_expr_children(self.ast, e, &mut |c| ok &= self.expr(c, false));
                ok
            }
        }
    }

    /// `Some(..)` when `e` is the parameter or a member chain rooted at
    /// it: the type the chain reads off the clone's face, `None` when it
    /// leaves the face's fields.
    fn path(&self, e: ExprId) -> Option<Option<Type>> {
        match self.ast.get_expr(e) {
            Expr::Ident(n) if n == self.param => Some(Some(self.face.clone())),
            Expr::Member { obj, name } => {
                let base = self.path(*obj)??;
                // a property of a number, a string or an `any` value
                if layout_free(&base) {
                    return Some(Some(Type::Any));
                }
                Some(field(&base, name))
            }
            _ => None,
        }
    }

    fn mentions(&self, s: &Stmt) -> bool {
        let mut hit = false;
        visit_stmt_exprs(s, &mut |e| hit |= self.expr_mentions(e));
        hit || stmt_children_ref(s).into_iter().any(|c| self.mentions(c))
    }

    fn expr_mentions(&self, e: ExprId) -> bool {
        let own = match self.ast.get_expr(e) {
            Expr::Ident(n) => n == self.param,
            Expr::Closure { captures, .. } => captures.iter().any(|c| c == self.param),
            Expr::ArrowFn { body, .. } => body.iter().any(|s| self.mentions(s)),
            _ => false,
        };
        let mut hit = own;
        visit_expr_children(self.ast, e, &mut |c| hit |= self.expr_mentions(c));
        hit
    }
}

/// The type of field `name` of `t`, through a nullable.
fn field(t: &Type, name: &str) -> Option<Type> {
    match t {
        Type::Nullable(inner, _) => field(inner, name),
        Type::Struct(fs) => fs.iter().find(|(k, _)| k == name).map(|(_, t)| t.clone()),
        _ => None,
    }
}

/// A value whose reads carry no struct layout of their own.
fn layout_free(t: &Type) -> bool {
    match t {
        Type::Nullable(inner, _) => layout_free(inner),
        Type::Number | Type::String | Type::Boolean | Type::BigInt | Type::Any => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests;

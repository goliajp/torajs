//! Where an expression's value, and each of its children's, lands.

use super::{CALLEE, GLOBAL, Pos, TARGET, Walk};
use crate::ast::{BinOp, Expr, ExprId};

impl Walk<'_> {
    pub(super) fn expr(&mut self, e: ExprId, p: Pos, f: u32, ret: Option<u32>) {
        let i = e.0 as usize;
        if self.pos[i] != Pos::Unseen {
            self.pos[i] = Pos::Unsafe;
            return;
        }
        self.pos[i] = p;
        self.owner[i] = f;
        let ast = self.ast;
        let go = |w: &mut Self, c: ExprId, p: Pos| w.expr(c, p, f, ret);
        match ast.get_expr(e) {
            Expr::BinOp { op, left, right } => {
                let p = match op {
                    BinOp::LAnd | BinOp::LOr => Pos::Cover(e),
                    _ => Pos::Safe,
                };
                go(self, *left, p);
                go(self, *right, p);
            }
            Expr::Unary { expr, .. }
            | Expr::TypeOf { expr }
            | Expr::Delete { expr }
            | Expr::PostIncr { target: expr, .. } => go(self, *expr, Pos::Safe),
            Expr::InstanceOf { expr, rhs } => {
                go(self, *expr, Pos::Tested(e));
                // a target other than a class's own cell goes to the
                // operator as an `any`, and a `[Symbol.hasInstance]` it
                // carries runs with it as `this`
                let p = match ast.get_expr(*rhs) {
                    Expr::Ident(n) if n.starts_with("__class_") => Pos::Safe,
                    _ => Pos::Unsafe,
                };
                go(self, *rhs, p);
            }
            Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => go(self, *obj, Pos::Obj(e)),
            Expr::Index { obj, index } | Expr::OptIndex { obj, index } => {
                go(self, *obj, Pos::Obj(e));
                go(self, *index, Pos::Unsafe);
            }
            Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                self.flags[callee.0 as usize] |= CALLEE;
                go(self, *callee, Pos::Safe);
                let direct =
                    matches!(ast.get_expr(*callee), Expr::Ident(n) if n.starts_with("__cm_"));
                for (k, a) in args.iter().enumerate() {
                    let forward =
                        k == 1 && matches!(ast.get_expr(*a), Expr::Ident(n) if n == "__new_target");
                    let p = match (direct, k) {
                        (true, 0) => Pos::Recv(e),
                        _ if direct && forward => Pos::Safe,
                        _ => Pos::Unsafe,
                    };
                    go(self, *a, p);
                }
            }
            Expr::Assign { target, value } => {
                self.flags[target.0 as usize] |= TARGET;
                go(self, *target, Pos::Safe);
                if let Expr::Ident(n) = ast.get_expr(*target) {
                    let scope = if f != 0 && self.locals.contains(&(f, n.as_str())) {
                        f
                    } else {
                        GLOBAL
                    };
                    self.bind(scope, n, *value, f, ret);
                } else {
                    go(self, *value, Pos::Cover(*target));
                }
            }
            Expr::Array(items) => items.iter().for_each(|x| go(self, *x, Pos::Cover(e))),
            Expr::ObjectLit { fields } => {
                for (_, v) in fields {
                    if let Some(k) = ast.objlit_computed_keys.get(v) {
                        go(self, *k, Pos::Unsafe);
                    }
                    go(self, *v, Pos::Cover(e));
                }
            }
            Expr::ArrowFn { params, body, .. } => {
                self.params(params, f);
                self.stmts(body, f, None);
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                go(self, *cond, Pos::Safe);
                go(self, *then_branch, Pos::Cover(e));
                go(self, *else_branch, Pos::Cover(e));
            }
            Expr::Sequence { left, right } => {
                go(self, *left, Pos::Safe);
                go(self, *right, Pos::Cover(e));
            }
            Expr::As { expr, .. } => go(self, *expr, Pos::Cover(e)),
            Expr::Nullish { lhs, rhs } => {
                go(self, *lhs, Pos::Cover(e));
                go(self, *rhs, Pos::Cover(e));
            }
            Expr::Ident(n) if n == "__new_target" && p != Pos::Safe => self.new_target = true,
            e => {
                for c in crate::ast::desugar_with::walk::expr_node_children(e) {
                    go(self, c, Pos::Unsafe);
                }
            }
        }
    }
}

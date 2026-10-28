//! The return shapes that give a function an owned copy (`super`).

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, BinOp, Expr, ExprId, PropKey, Stmt};

pub(super) type ExprTypes = HashMap<ExprId, crate::check::Type>;

/// The return shapes that call a value the frame holds.
pub(super) struct Shapes<'a> {
    pub(super) ast: &'a Ast,
    pub(super) types: &'a ExprTypes,
    /// Every property key the program writes by name, built on first
    /// use (see [`written_keys`]).
    pub(super) keys: std::cell::OnceCell<HashSet<PropKey>>,
}

impl Shapes<'_> {
    /// Whether `s` holds a `return` whose call, in a tail position of
    /// the return expression, calls a value its frame holds: a call's
    /// result, or a method read off an `any` receiver under a key the
    /// program writes.
    pub(super) fn has_held_callee_return(&self, s: &Stmt) -> bool {
        let any = |b: &[Stmt]| b.iter().any(|s| self.has_held_callee_return(s));
        match s {
            Stmt::Return(Some(e)) => self.tail_calls_held(*e),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.has_held_callee_return(then_branch)
                    || else_branch
                        .as_deref()
                        .is_some_and(|e| self.has_held_callee_return(e))
            }
            Stmt::While { body, .. }
            | Stmt::DoWhile { body, .. }
            | Stmt::For { body, .. }
            | Stmt::Labeled { body, .. } => self.has_held_callee_return(body),
            Stmt::Block(b) | Stmt::Multi(b) => any(b),
            Stmt::Switch { cases, default, .. } => {
                cases.iter().any(|c| any(&c.body)) || default.as_deref().is_some_and(any)
            }
            _ => false,
        }
    }

    fn tail_calls_held(&self, e: ExprId) -> bool {
        let ast = self.ast;
        let e = crate::ssa_lower_return_borrow::peel_passthrough(ast, e);
        match *ast.get_expr(e) {
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => self.tail_calls_held(then_branch) || self.tail_calls_held(else_branch),
            Expr::BinOp {
                op: BinOp::LAnd | BinOp::LOr,
                right,
                ..
            }
            | Expr::Nullish { rhs: right, .. } => self.tail_calls_held(right),
            Expr::Call { callee, .. } => {
                let callee = crate::ssa_lower_return_borrow::peel_passthrough(ast, callee);
                match ast.get_expr(callee) {
                    Expr::Call { .. } => true,
                    // the copy is entered only when the receiver's own
                    // data property holds a closure of the function,
                    // which takes a write of that key
                    Expr::Member { obj, name } => {
                        matches!(self.types.get(obj), Some(crate::check::Type::Any))
                            && (self.keys.get_or_init(|| written_keys(ast)))
                                .contains(&PropKey::from(name))
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

/// The property keys the program spells out where it stores a value:
/// an assignment to `o.k` or `o["k"]`, and an object literal's key. A
/// key it stores under otherwise (computed at run time, or through
/// `Object.defineProperty`) is not in the set, and a method stored
/// under it keeps a frame per round.
fn written_keys(ast: &Ast) -> HashSet<PropKey> {
    let mut keys = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } => match ast.get_expr(*target) {
                Expr::Member { name, .. } => {
                    keys.insert(PropKey::from(name));
                }
                Expr::Index { index, .. } => {
                    if let Expr::String(s) = ast.get_expr(*index) {
                        keys.insert(PropKey::from(s.clone()));
                    }
                }
                _ => {}
            },
            Expr::ObjectLit { fields } => keys.extend(fields.iter().map(|(k, _)| k.clone())),
            _ => {}
        }
    }
    keys
}

//! The branch and loop statements of the scope walk: each arm, loop
//! binding and body a block of its own.

use std::collections::HashMap;

use super::Walk;
use crate::ast::Stmt;

impl<'a> Walk<'a> {
    /// The branches, each arm a block of its own.
    pub(super) fn compound(&mut self, s: &'a Stmt) {
        match s {
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.exprs(*cond);
                self.block(vec![then_branch]);
                if let Some(e) = else_branch {
                    self.block(vec![e]);
                }
            }
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.exprs(*scrutinee);
                cases.iter().for_each(|c| self.exprs(c.value));
                let arms = (cases.iter().flat_map(|c| &c.body)).chain(default.iter().flatten());
                self.block(arms.collect());
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.block(body.iter().collect());
                match catch_param {
                    Some(p) => self.bound(p, catch_body.iter().collect()),
                    None => self.block(catch_body.iter().collect()),
                }
                if let Some(f) = finally_body {
                    self.block(f.iter().collect());
                }
            }
            _ => self.loops(s),
        }
    }

    /// The loops, each binding and body a block of its own.
    fn loops(&mut self, s: &'a Stmt) {
        match s {
            Stmt::While { cond, body } | Stmt::DoWhile { cond, body } => {
                self.exprs(*cond);
                self.block(vec![body]);
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                self.frames.push(HashMap::new());
                if let Some(i) = init {
                    self.predeclare(&[i]);
                    self.stmt(i);
                }
                cond.iter().chain(step).for_each(|e| self.exprs(*e));
                self.block(vec![body]);
                self.frames.pop();
            }
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => {
                self.exprs(*parent);
                self.exprs(*sep);
                self.bound(var_name, vec![body]);
            }
            Stmt::ForOf {
                var_name,
                elem_expr,
                forin_obj,
                body,
                ..
            } => {
                std::iter::once(elem_expr)
                    .chain(forin_obj)
                    .for_each(|e| self.exprs(*e));
                self.bound(var_name, vec![body]);
            }
            _ => {}
        }
    }
}

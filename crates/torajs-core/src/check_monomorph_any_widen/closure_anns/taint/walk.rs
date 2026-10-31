//! The walk over a widened body and the closures it builds: the
//! closures, the positions they are handed to, and the bindings whose
//! value can carry a widened parameter.

use std::collections::{HashMap, HashSet};

use super::closure_name;
use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// A binding the walk can taint: by the expressions or names its value
/// is read from, or unconditionally.
pub(super) struct Binding {
    pub(super) name: String,
    pub(super) from: Vec<ExprId>,
    pub(super) from_names: Vec<String>,
    pub(super) always: bool,
}

#[derive(Default)]
pub(super) struct Walk {
    pub(super) queue: Vec<String>,
    pub(super) seen: HashSet<String>,
    pub(super) captures: HashMap<String, Vec<String>>,
    pub(super) sites: HashMap<String, Vec<Option<(ExprId, usize)>>>,
    pub(super) bindings: Vec<Binding>,
    pub(super) params: HashSet<String>,
}

impl Walk {
    /// Record the closures, positions and bindings of one body.
    pub(super) fn scan(&mut self, ast: &Ast, body: &[Stmt]) {
        for s in body {
            self.stmt(ast, s);
            visit_stmt_exprs(s, &mut |e| self.expr(ast, e));
        }
    }

    fn stmt(&mut self, ast: &Ast, s: &Stmt) {
        match s {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                ..
            } => {
                if type_ann.is_some()
                    && let Some(cl) = closure_name(ast, *init)
                {
                    self.sites.entry(cl.to_string()).or_default().push(None);
                }
                self.bind(name, vec![*init], Vec::new());
            }
            Stmt::UsingDecl { name, init, .. } => self.bind(name, vec![*init], Vec::new()),
            Stmt::ForOf {
                var_name,
                src_ident,
                i_ident,
                elem_expr,
                forin_obj,
                body,
                ..
            } => {
                let from = [*elem_expr].into_iter().chain(*forin_obj).collect();
                self.bind(var_name, from, vec![src_ident.clone(), i_ident.clone()]);
                self.stmt(ast, body);
            }
            Stmt::ForOfSplitIter {
                var_name,
                parent,
                sep,
                body,
            } => {
                self.bind(var_name, vec![*parent, *sep], Vec::new());
                self.stmt(ast, body);
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                if let Some(p) = catch_param {
                    self.bindings.push(Binding {
                        name: p.clone(),
                        from: Vec::new(),
                        from_names: Vec::new(),
                        always: true,
                    });
                }
                for st in body
                    .iter()
                    .chain(catch_body)
                    .chain(finally_body.iter().flatten())
                {
                    self.stmt(ast, st);
                }
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.stmt(ast, then_branch);
                if let Some(b) = else_branch {
                    self.stmt(ast, b);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                self.stmt(ast, body)
            }
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    self.stmt(ast, i);
                }
                self.stmt(ast, body);
            }
            Stmt::Switch { cases, default, .. } => {
                for st in cases
                    .iter()
                    .flat_map(|c| &c.body)
                    .chain(default.iter().flatten())
                {
                    self.stmt(ast, st);
                }
            }
            Stmt::Block(v) | Stmt::Multi(v) => {
                for st in v {
                    self.stmt(ast, st);
                }
            }
            Stmt::ExportDecl { inner, .. } => {
                if let Some(i) = inner {
                    self.stmt(ast, i);
                }
            }
            Stmt::Expr(_)
            | Stmt::Return(_)
            | Stmt::Throw(_)
            | Stmt::Yield(_)
            | Stmt::YieldInto { .. }
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::TypeDecl { .. }
            | Stmt::AmbientDecl { .. }
            | Stmt::ImportDecl { .. }
            | Stmt::FnDecl { .. }
            | Stmt::ClassDecl { .. } => {}
        }
    }

    fn bind(&mut self, name: &str, from: Vec<ExprId>, from_names: Vec<String>) {
        self.bindings.push(Binding {
            name: name.to_string(),
            from,
            from_names,
            always: false,
        });
    }

    /// Record the closures `e` builds, the positions they are handed
    /// to and the names its assignments write.
    fn expr(&mut self, ast: &Ast, e: ExprId) {
        match ast.get_expr(e) {
            Expr::Closure { fn_name, captures } => {
                self.captures.insert(fn_name.clone(), captures.clone());
                self.found(fn_name);
            }
            Expr::Ident(n) if n.starts_with("__closure_") => self.found(n),
            Expr::Assign { target, value } => {
                if let Expr::Ident(n) = ast.get_expr(*target) {
                    self.bind(n, vec![*value], Vec::new());
                }
            }
            Expr::Call { args, .. }
            | Expr::OptCall { args, .. }
            | Expr::NewDynamic { args, .. }
            | Expr::New { args, .. }
            | Expr::Super { args } => {
                for (k, &a) in args.iter().enumerate() {
                    self.handed(ast, a, (e, k));
                }
            }
            _ => {}
        }
        visit_expr_children(ast, e, &mut |c| self.expr(ast, c));
    }

    /// Record argument `a` (or the literal elements it holds) as handed
    /// to `site`.
    fn handed(&mut self, ast: &Ast, a: ExprId, site: (ExprId, usize)) {
        if let Some(cl) = closure_name(ast, a) {
            self.sites
                .entry(cl.to_string())
                .or_default()
                .push(Some(site));
            return;
        }
        let inner: Vec<ExprId> = match ast.get_expr(a) {
            Expr::Array(items) => items.clone(),
            Expr::ObjectLit { fields } => fields.iter().map(|(_, v)| *v).collect(),
            Expr::Spread { expr } => vec![*expr],
            _ => return,
        };
        for x in inner {
            self.handed(ast, x, site);
        }
    }

    fn found(&mut self, name: &str) {
        if self.seen.insert(name.to_string()) {
            self.queue.push(name.to_string());
        }
    }
}

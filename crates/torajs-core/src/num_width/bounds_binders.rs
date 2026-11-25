//! Every binding site in the module, by name — the half of the
//! [`super::bounds_evict`] census that statements carry rather than
//! expressions.

use crate::ast::{Ast, Expr, ExprId, StaticInit, Stmt};
use crate::ssa::id_hash::{HashMap, HashSet};

/// The prefix of the binding the parser holds a for-of source in.
const FOR_OF_SRC: &str = "__forof_src_";

pub(super) struct Binders<'a> {
    pub(super) ast: &'a Ast,
    pub(super) declared: HashSet<String>,
    /// Names with a binding that is a `let` / `const` of a fresh array
    /// or string literal.
    pub(super) fresh: HashSet<String>,
    /// Names with any other binding, or a use that hands the value on.
    pub(super) shared: HashSet<String>,
    /// Names bound more than once anywhere in the module.
    pub(super) rebound: HashSet<String>,
    /// The source a for-of over an expression evaluates once into a
    /// binding of its own (`__forof_src_<id>`), by that binding.
    pub(super) for_of_src: HashMap<String, ExprId>,
}

impl<'a> Binders<'a> {
    pub(super) fn new(ast: &'a Ast) -> Self {
        Binders {
            ast,
            declared: HashSet::default(),
            fresh: HashSet::default(),
            shared: HashSet::default(),
            rebound: HashSet::default(),
            for_of_src: HashMap::default(),
        }
    }

    pub(super) fn bind(&mut self, name: &str, fresh: bool) {
        if !self.declared.insert(name.to_string()) {
            self.rebound.insert(name.to_string());
        }
        if fresh {
            self.fresh.insert(name.to_string());
        } else {
            self.shared.insert(name.to_string());
        }
    }

    fn seq(&mut self, v: &[Stmt]) {
        v.iter().for_each(|s| self.stmt(s));
    }

    pub(super) fn fn_parts(&mut self, params: &[crate::ast::Param], body: &[Stmt]) {
        for p in params {
            self.bind(&p.name, false);
        }
        self.seq(body);
    }

    /// A literal with no holes: a hole reads through the prototype.
    fn fresh_init(&self, init: ExprId) -> bool {
        match self.ast.get_expr(init) {
            Expr::Array(items) => items
                .iter()
                .all(|e| !matches!(self.ast.get_expr(*e), Expr::Elision | Expr::Spread { .. })),
            Expr::String(_) => true,
            _ => false,
        }
    }

    /// A `let` / `const` / `var` binding; the parser's binding of a
    /// for-of source also records the source.
    fn bind_let(&mut self, name: &str, init: ExprId, is_var: bool) {
        // a name the parser mints once; a second binding of it is not
        // the loop's
        if name.starts_with(FOR_OF_SRC) {
            if self.declared.contains(name) {
                self.for_of_src.remove(name);
            } else {
                self.for_of_src.insert(name.to_string(), init);
            }
        }
        self.bind(name, !is_var && self.fresh_init(init))
    }

    /// Every variant is named, so a new statement shape has to decide
    /// what it binds.
    pub(super) fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::LetDecl {
                name, init, is_var, ..
            } => self.bind_let(name, *init, *is_var),
            Stmt::Expr(_)
            | Stmt::Break(_)
            | Stmt::Continue(_)
            | Stmt::Throw(_)
            | Stmt::Return(_)
            | Stmt::Yield(_)
            | Stmt::TypeDecl { .. } => {}
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                self.stmt(then_branch);
                if let Some(e) = else_branch {
                    self.stmt(e);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                self.stmt(body)
            }
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    self.stmt(i);
                }
                self.stmt(body);
            }
            Stmt::Switch { cases, default, .. } => {
                cases.iter().for_each(|c| self.seq(&c.body));
                if let Some(d) = default {
                    self.seq(d);
                }
            }
            Stmt::ForOfSplitIter { var_name, body, .. } => {
                self.bind(var_name, false);
                self.stmt(body);
            }
            // the source name counts as a binding too: a for-of hands
            // its source to the iteration protocol
            Stmt::ForOf {
                var_name,
                src_ident,
                i_ident,
                body,
                ..
            } => {
                self.bind(var_name, false);
                self.bind(src_ident, false);
                self.bind(i_ident, false);
                self.stmt(body);
            }
            Stmt::UsingDecl { name, .. } => self.bind(name, false),
            // `declare` names a global-object property, which may be
            // an accessor: not a binding a read of which is inert
            Stmt::AmbientDecl { name, .. } => {
                self.shared.insert(name.clone());
            }
            Stmt::YieldInto { var, .. } => self.bind(var, false),
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                if let Some(p) = catch_param {
                    self.bind(p, false);
                }
                self.seq(body);
                self.seq(catch_body);
                if let Some(f) = finally_body {
                    self.seq(f);
                }
            }
            Stmt::Block(v) | Stmt::Multi(v) => self.seq(v),
            Stmt::FnDecl {
                name, params, body, ..
            } => {
                self.bind(name, false);
                self.fn_parts(params, body);
            }
            Stmt::ClassDecl {
                name,
                static_init,
                ctor,
                methods,
                static_methods,
                ..
            } => {
                self.bind(name, false);
                for si in static_init {
                    if let StaticInit::Block(v) = si {
                        self.seq(v);
                    }
                }
                if let Some(c) = ctor {
                    self.fn_parts(&c.params, &c.body);
                }
                for m in methods.iter().chain(static_methods) {
                    self.fn_parts(&m.params, &m.body);
                }
            }
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                ..
            } => {
                for n in default.iter().chain(namespace) {
                    self.bind(n, false);
                }
                for (n, alias) in named {
                    self.bind(alias.as_ref().unwrap_or(n), false);
                }
            }
            // an exported binding reaches the importing module
            Stmt::ExportDecl { inner, named, .. } => {
                if let Some(i) = inner {
                    self.stmt(i);
                    let mut names = HashSet::default();
                    super::let_names::collect_let_names(i, &mut names);
                    self.shared.extend(names);
                    if let Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } = &**i {
                        self.shared.insert(name.clone());
                    }
                }
                for (n, alias) in named {
                    self.shared.insert(n.clone());
                    self.shared.extend(alias.iter().cloned());
                }
            }
        }
    }
}

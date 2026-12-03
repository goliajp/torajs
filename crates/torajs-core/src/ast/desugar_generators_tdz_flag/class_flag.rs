//! A class declaration defined ahead of the place its binding is
//! initialized: an asynchronous module's class whose definition runs no
//! user code is defined in the synchronous pass, while its binding
//! stays in its dead zone until the module's run function reaches the
//! declaration (§8.1.1.1 step 4, §15.7.14 runs no code of its own for
//! it, so only the binding's state moves). The caller sets `flag` there;
//! every reference of the code that may run before reads it.

use super::{Site, Step, params_bind, rewrite_steps};
use crate::ast::class_globals_shadow_decls::is_class_expr_synth;
use crate::ast::desugar_with::walk::{stmt_children, stmt_exprs};
use crate::ast::{Ast, ClassCtor, ClassMethod, Expr, ExprId, Param, StaticInit, Stmt};

mod expr;
mod scope;

use scope::{declares, var_binds};

/// The flag of a class that stays: `<prefix><module>_<class>`.
pub(crate) fn class_flag_name(module: usize, class: &str) -> String {
    format!("{FLAG_PREFIX}{module}_{class}")
}

const FLAG_PREFIX: &str = "__tlacls";

/// A name a guard of a class's own name reads: the flag, a top-level
/// binding, and the raiser and error factories its raises call. None is a capture
/// of a class declared where the guard stands.
pub(crate) fn is_class_guard_name(n: &str) -> bool {
    n.starts_with(FLAG_PREFIX)
        || n == crate::ast::dflt_param_tdz::TDZ_RAISE
        || n == "__new_ReferenceError"
        || n == "__new_TypeError"
}

/// A name some dead-zone guard reads: a class flag's, or that of a
/// binding initialized at its import.
pub(crate) fn is_guard_name(ast: &Ast, n: &str) -> bool {
    is_class_guard_name(n) || ast.is_dyn_init_guard_name(n)
}

/// Every reference to the class `name` that may run before the run
/// function sets `flag` goes through it: those in the functions and the
/// other classes' bodies of `kept` (the module's statements that stay
/// at the top level) and those in `run[..at]`, at any depth, outside
/// the scopes that bind `name` again. A read, write or update of the
/// name, and a node that reads it first (`new name()`, `name.m()`,
/// `x instanceof name`, a class that extends it), is guarded.
pub(crate) fn guard_class_references(
    ast: &mut Ast,
    kept: &mut [Stmt],
    run: &mut Vec<Stmt>,
    at: usize,
    name: &str,
    flag: &str,
) {
    let mut w = Walk {
        ast,
        name,
        sites: Vec::new(),
        lifted: Vec::new(),
        heritage: None,
    };
    for s in kept.iter_mut() {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_mut(),
            other => other,
        };
        if w.binds_name(s) {
            continue;
        }
        match s {
            Stmt::FnDecl { params, body, .. } => w.function(params, body),
            // a class that stays is defined in the synchronous pass, its
            // heritage resolved there
            Stmt::ClassDecl {
                name: n,
                ctor,
                methods,
                static_methods,
                ..
            } if n != name => w.class_bodies(ctor, methods, static_methods),
            _ => {}
        }
    }
    w.items(run, at);
    let sites = w.sites;
    rewrite_steps(ast, sites, name, flag);
}

struct Walk<'a> {
    ast: &'a mut Ast,
    name: &'a str,
    sites: Vec<Step>,
    /// The class expressions extending the name that the parser lifted
    /// ahead of the statement holding them: each is defined where its
    /// use site is evaluated, so that is where the name is read.
    lifted: Vec<String>,
    /// Set while walking a lifted class expression's heritage outside
    /// any function in it: a node there that reads the name is not
    /// guarded where the class is lifted to, only noted (`Some(true)`),
    /// and the class's use site is guarded as a whole instead.
    heritage: Option<bool>,
}

impl Walk<'_> {
    /// A function's own scope: its parameters, then its body, which a
    /// `var` of the name anywhere in it binds as a whole (§10.2.11). A
    /// parameter default sees the parameters but not the body.
    fn function(&mut self, params: &[Param], body: &mut Vec<Stmt>) {
        if params_bind(params, self.name) {
            return;
        }
        for d in params.iter().filter_map(|p| p.default) {
            self.expr(d);
        }
        if var_binds(body, self.name) {
            return;
        }
        self.list(body);
    }

    /// A block's statement list, skipped when the block declares the
    /// name itself (§14.2.2).
    fn list(&mut self, v: &mut Vec<Stmt>) {
        if v.iter().any(|s| declares(s, self.name)) {
            return;
        }
        let n = v.len();
        self.items(v, n);
    }

    /// The first `end` statements of a list. A class extending the name
    /// reads it first thing in its definition (§15.7.14 step 8), so a
    /// guarded read of the name goes just before the declaration: the
    /// heritage itself stays a bare name the class lowering resolves. A
    /// lifted class expression is guarded at its use site instead.
    fn items(&mut self, v: &mut Vec<Stmt>, end: usize) {
        let mut extends: Vec<usize> = Vec::new();
        for (i, s) in v[..end].iter_mut().enumerate() {
            if self.binds_name(s) {
                continue;
            }
            if self.extends_name(s) {
                match s {
                    Stmt::ClassDecl { name, .. } if is_class_expr_synth(name) => {
                        self.lifted.push(name.clone())
                    }
                    _ => extends.push(i),
                }
            }
            self.stmt(s);
        }
        for i in extends.into_iter().rev() {
            let read = self.ast.add_expr(Expr::Ident(self.name.to_string()));
            self.sites.push(Step::Site(Site::Read(read)));
            v.insert(i, Stmt::Expr(read));
        }
    }

    fn extends_name(&self, s: &Stmt) -> bool {
        matches!(s, Stmt::ClassDecl { parent: Some(p), .. } if self.is_name(*p))
    }

    /// A named class expression lifted under its synth name, whose own
    /// name is the name: the class scope binds it around the heritage
    /// and the bodies (§15.7.14 steps 3 and 6), so none of them reads
    /// the module's class.
    fn binds_name(&self, s: &Stmt) -> bool {
        matches!(s, Stmt::ClassDecl { name: n, .. }
            if is_class_expr_synth(n)
                && self.ast.class_own_display_name(n) == Some(self.name))
    }

    fn is_name(&self, e: ExprId) -> bool {
        matches!(self.ast.get_expr(e), Expr::Ident(n) if n == self.name)
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match s {
            Stmt::FnDecl { params, body, .. } => self.function(params, body),
            Stmt::ClassDecl { .. } => self.class(s),
            Stmt::Block(v) => self.list(v),
            Stmt::Multi(v) => {
                let n = v.len();
                self.items(v, n);
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                self.list(body);
                if catch_param.as_deref() != Some(self.name) {
                    self.list(catch_body);
                }
                if let Some(f) = finally_body {
                    self.list(f);
                }
            }
            // the loop's own `let` / `const` covers its head and body
            Stmt::For { init: Some(i), .. } if declares(i, self.name) => {}
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. }
                if var_name == self.name => {}
            // the case block is one scope, its selectors inside it
            Stmt::Switch {
                scrutinee,
                cases,
                default,
                ..
            } => {
                self.expr(*scrutinee);
                let bodies = cases
                    .iter()
                    .flat_map(|c| &c.body)
                    .chain(default.iter().flatten());
                if bodies.into_iter().any(|s| declares(s, self.name)) {
                    return;
                }
                for c in cases.iter_mut() {
                    self.expr(c.value);
                    let n = c.body.len();
                    self.items(&mut c.body, n);
                }
                if let Some(d) = default {
                    let n = d.len();
                    self.items(d, n);
                }
            }
            other => {
                for root in stmt_exprs(other) {
                    self.expr(root);
                }
                for c in stmt_children(other) {
                    self.stmt(c);
                }
            }
        }
    }

    /// A class defined where the code runs: its heritage (unless it is
    /// the bare name, which [`Self::items`] guards), its static
    /// initializers and its bodies. A lifted class expression's
    /// heritage is evaluated where the expression stands, not where it
    /// is lifted to: one that reads the name directly has its use site
    /// guarded instead, and only the functions in it are walked here.
    fn class(&mut self, s: &mut Stmt) {
        if self.binds_name(s) {
            return;
        }
        let extends = self.extends_name(s);
        let Stmt::ClassDecl {
            name,
            parent,
            static_init,
            ctor,
            methods,
            static_methods,
            ..
        } = s
        else {
            return;
        };
        if let Some(p) = parent.filter(|_| !extends) {
            if is_class_expr_synth(name) {
                let outer = self.heritage.replace(false);
                self.expr(p);
                if std::mem::replace(&mut self.heritage, outer) == Some(true) {
                    self.lifted.push(name.clone());
                }
            } else {
                self.expr(p);
            }
        }
        for i in static_init.iter_mut() {
            match i {
                StaticInit::Field(f) => self.expr(f.init),
                StaticInit::Block(b) => self.function(&[], b),
            }
        }
        self.class_bodies(ctor, methods, static_methods);
    }

    /// A class's constructor (its instance field initializers folded
    /// in) and methods.
    fn class_bodies(
        &mut self,
        ctor: &mut Option<ClassCtor>,
        methods: &mut [ClassMethod],
        static_methods: &mut [ClassMethod],
    ) {
        if let Some(c) = ctor {
            self.function(&c.params, &mut c.body);
        }
        for m in methods.iter_mut().chain(static_methods.iter_mut()) {
            self.function(&m.params, &mut m.body);
        }
    }
}

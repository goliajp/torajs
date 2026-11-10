//! The values a single-file check cannot type: a name the file
//! imports, a `this` no class declares, and every binding, function or
//! class whose type is made from one of those. The checker types a name
//! it cannot resolve, and a function's unbound `this`, as `any`; a
//! value computed from one would then print `any` too, which says
//! nothing of the value.
//!
//! Scopes are tracked only as far as a function's parameters shadow a
//! name: otherwise a name counts as unseen wherever it is declared once
//! from an unseen value, which can only leave a type unprinted, never
//! print a wrong one.

use std::collections::HashSet;

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::{Ast, Expr, ExprId, Param, StaticInit, Stmt};
use crate::ast_collect_fn_closure_target::fn_returns;

pub(super) struct Unseen {
    names: HashSet<String>,
}

/// An expression a declaration's type is made from, with the
/// parameters of the function it sits in.
type Root<'a> = (ExprId, &'a [Param]);

/// A declared name, its roots, and whether they sit in a class (whose
/// `this` the class types).
type Dep<'a> = (&'a str, Vec<Root<'a>>, bool);

impl Unseen {
    /// The unseen names of `ast`: the imports, then whatever is
    /// declared from an unseen value, to a fixpoint.
    pub fn of(ast: &Ast) -> Unseen {
        let mut names = HashSet::new();
        let mut deps: Vec<Dep> = Vec::new();
        let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
        for e in &ast.exprs {
            if let Expr::ArrowFn { body, .. } = e {
                stack.extend(body.iter());
            }
        }
        while let Some(s) = stack.pop() {
            match s {
                Stmt::ImportDecl {
                    default,
                    namespace,
                    named,
                    ..
                } => {
                    let local = named.iter().map(|(o, a)| a.as_ref().unwrap_or(o));
                    names.extend(default.iter().chain(namespace).chain(local).cloned());
                }
                Stmt::LetDecl {
                    name,
                    type_ann: None,
                    init,
                    ..
                } => deps.push((name, vec![(*init, &[])], false)),
                Stmt::FnDecl {
                    name,
                    params,
                    return_type,
                    body,
                    ..
                } => deps.push((name, signature_roots(params, return_type, body), false)),
                Stmt::ClassDecl {
                    name,
                    static_init,
                    ctor,
                    methods,
                    static_methods,
                    ..
                } => {
                    let mut roots = Vec::new();
                    for m in methods.iter().chain(static_methods) {
                        roots.extend(signature_roots(&m.params, &m.return_type, &m.body));
                        stack.extend(m.body.iter());
                    }
                    // the field initializers run in the constructor
                    if let Some(c) = ctor {
                        let ps: &[Param] = &c.params;
                        for st in &c.body {
                            visit_stmt_exprs(st, &mut |e| roots.push((e, ps)));
                        }
                        roots.extend(ps.iter().filter_map(|p| p.default).map(|d| (d, ps)));
                        stack.extend(c.body.iter());
                    }
                    for si in static_init {
                        match si {
                            StaticInit::Field(f) if f.type_ann.is_empty() => {
                                roots.push((f.init, &[]))
                            }
                            StaticInit::Field(_) => {}
                            StaticInit::Block(b) => stack.extend(b.iter()),
                        }
                    }
                    deps.push((name, roots, true));
                }
                _ => {}
            }
            crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
        }
        let mut u = Unseen { names };
        loop {
            let mut grew = false;
            for (name, roots, in_class) in &deps {
                if u.names.contains(*name) {
                    continue;
                }
                let hit = roots.iter().any(|(r, ps)| {
                    let mut shadow = ps.iter().map(|p| p.name.as_str()).collect();
                    u.reads_in(ast, *r, *in_class, &mut shadow)
                });
                if hit {
                    u.names.insert(name.to_string());
                    grew = true;
                }
            }
            if !grew {
                return u;
            }
        }
    }

    /// Does `eid`, in a function whose parameters are `params`, read
    /// an unseen value? A nested function is looked into only where its
    /// type depends on its body: its returns when it does not write a
    /// return type, and its parameters' defaults.
    pub fn reads(&self, ast: &Ast, eid: ExprId, params: &[Param]) -> bool {
        let mut shadow = params.iter().map(|p| p.name.as_str()).collect();
        self.reads_in(ast, eid, false, &mut shadow)
    }

    /// [`Self::reads`], `in_class` for an expression in a class body,
    /// with the parameter names in `shadow` bound around `eid`.
    fn reads_in<'a>(
        &self,
        ast: &'a Ast,
        eid: ExprId,
        in_class: bool,
        shadow: &mut Vec<&'a str>,
    ) -> bool {
        match ast.get_expr(eid) {
            Expr::Ident(n) => self.names.contains(n) && !shadow.contains(&n.as_str()),
            Expr::This => !in_class,
            Expr::New {
                class_name, args, ..
            } => {
                (self.names.contains(class_name) && !shadow.contains(&class_name.as_str()))
                    || args
                        .iter()
                        .any(|a| self.reads_in(ast, *a, in_class, shadow))
            }
            Expr::ArrowFn {
                params,
                return_type,
                body,
            } => {
                let depth = shadow.len();
                shadow.extend(params.iter().map(|p| p.name.as_str()));
                let hit = signature_roots(params, return_type, body)
                    .into_iter()
                    .any(|(r, _)| self.reads_in(ast, r, in_class, shadow));
                shadow.truncate(depth);
                hit
            }
            _ => {
                let mut kids = Vec::new();
                visit_expr_children(ast, eid, &mut |c| kids.push(c));
                kids.into_iter()
                    .any(|c| self.reads_in(ast, c, in_class, shadow))
            }
        }
    }
}

/// The expressions a function's type is made from: the defaults of
/// its unannotated parameters, and its returns when it writes no
/// return type.
fn signature_roots<'a>(
    params: &'a [Param],
    return_type: &Option<String>,
    body: &[Stmt],
) -> Vec<Root<'a>> {
    let mut roots: Vec<Root> = params
        .iter()
        .filter(|p| p.type_ann.is_none())
        .filter_map(|p| p.default)
        .map(|d| (d, params))
        .collect();
    if return_type.is_none() {
        roots.extend(fn_returns(body).into_iter().map(|r| (r, params)));
    }
    roots
}

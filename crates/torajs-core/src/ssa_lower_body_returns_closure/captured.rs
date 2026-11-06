//! A lifted closure returning one of its captures (`const h = () => f`).
//!
//! The lifted body has no declaration of the captured name, so the
//! body-local predicates cannot see what the slot holds. The binding
//! lives in the scope that creates the closure, and its repr there
//! decides: a slot holding a cell (a closure literal, `null` /
//! `undefined` or no initializer, an `any` box, or a copy of one of
//! those) hands the cell back, which a fn-sig return would
//! `call_indirect` as a code address and leave without a boxed adapter.
//!
//! The answer is a whole-program table, built once per module on the
//! first question and cached by the width table. A module where no
//! lifted closure returns a name it does not bind itself stops after
//! one pass over the top-level functions.

use std::collections::{HashMap, HashSet};

use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
use crate::ast::stmt_nested_lists::for_each_nested_list;
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};

type Scope<'a> = (&'a [Param], &'a [Stmt]);

/// Can the lifted closure `params` / `body` return a capture at all:
/// a `return x` of a name nothing in the closure binds there.
pub(crate) fn may_return_capture(ast: &Ast, params: &[Param], body: &[Stmt]) -> bool {
    is_lifted(params) && !free_returns(ast, params, body).is_empty()
}

/// The lifted closures returning a capture whose binding, where the
/// closure is created, holds the cell repr of a callable.
pub(crate) fn cell_capture_rets(ast: &Ast) -> HashSet<String> {
    let fns: HashMap<&str, Scope<'_>> = (ast.stmts.iter())
        .filter_map(|s| match s {
            Stmt::FnDecl {
                name, params, body, ..
            } => Some((name.as_str(), (params.as_slice(), body.as_slice()))),
            _ => None,
        })
        .collect();
    let candidates: Vec<&str> = (fns.iter())
        .filter(|(_, (p, b))| may_return_capture(ast, p, b))
        .map(|(n, _)| *n)
        .collect();
    if candidates.is_empty() {
        return HashSet::new();
    }
    let mut cx = Cx {
        ast,
        sites: closure_sites(ast),
        fns,
        held: HashMap::new(),
    };
    (candidates.into_iter())
        .filter(|c| {
            let (params, body) = cx.fns[*c];
            (free_returns(ast, params, body).into_iter()).any(|n| cx.capture_holds_cell(c, n))
        })
        .map(String::from)
        .collect()
}

/// Where a lifted closure is created: the `Closure` node, the function
/// whose body holds it (`None` for the top level), and its captures.
struct Site<'a> {
    at: ExprId,
    creator: Option<&'a str>,
    captures: &'a [String],
}

struct Cx<'a> {
    ast: &'a Ast,
    fns: HashMap<&'a str, Scope<'a>>,
    sites: HashMap<&'a str, Site<'a>>,
    /// (lifted closure, capture) → does the capture hold a cell; an
    /// entry is in place (`false`) while it is being computed, which
    /// ends a cycle of closures capturing through each other.
    held: HashMap<(&'a str, String), bool>,
}

impl<'a> Cx<'a> {
    /// Does the capture `n` of the lifted closure `name` hold a cell
    /// where the closure is created?
    fn capture_holds_cell(&mut self, name: &'a str, n: &str) -> bool {
        let Some(site) = self.sites.get(name) else {
            return false;
        };
        if !site.captures.iter().any(|c| c == n) {
            return false;
        }
        let key = (name, n.to_string());
        if let Some(h) = self.held.get(&key) {
            return *h;
        }
        self.held.insert(key.clone(), false);
        let (creator, at) = (site.creator, site.at);
        let h = self.holds_cell(creator, at, n, &mut HashSet::new());
        self.held.insert(key, h);
        h
    }

    /// Does `n`, read at `at` inside `creator`, hold a cell? A capture
    /// of a lifted creator answers through that creator's own site.
    fn holds_cell(
        &mut self,
        creator: Option<&'a str>,
        at: ExprId,
        n: &str,
        visiting: &mut HashSet<String>,
    ) -> bool {
        if !visiting.insert(n.to_string()) {
            return false;
        }
        let ast = self.ast;
        let (params, body) = match creator {
            Some(f) => self.fns[f],
            None => (&[][..], ast.stmts.as_slice()),
        };
        if let Some(p) = params.iter().find(|p| p.name == n) {
            return p.type_ann.as_deref() == Some("any");
        }
        let mut decls = lexical_decls(ast, body, at, n).unwrap_or_default();
        if decls.is_empty() {
            decls = var_decls(body, n);
        }
        if decls.is_empty() {
            return match creator {
                Some(f) if is_lifted(params) => self.capture_holds_cell(f, n),
                _ => false,
            };
        }
        decls.into_iter().any(|s| {
            let Stmt::LetDecl { type_ann, init, .. } = s else {
                return false;
            };
            if type_ann.as_deref() == Some("any") {
                return true;
            }
            match ast.get_expr(*init) {
                Expr::Closure { .. } | Expr::Null | Expr::Uninit => true,
                Expr::Ident(x) if x == "undefined" => true,
                Expr::Ident(x) => self.holds_cell(creator, at, x, visiting),
                _ => false,
            }
        })
    }
}

/// The `let` / `const` declarations of `n` in the innermost block of
/// `list` that both encloses `at` and declares `n`; `None` when no
/// such block does.
fn lexical_decls<'a>(ast: &Ast, list: &'a [Stmt], at: ExprId, n: &str) -> Option<Vec<&'a Stmt>> {
    // a `Multi` groups the declarations of one statement in this block
    let lexical = |s: &'a Stmt, out: &mut Vec<&'a Stmt>| {
        let group = match s {
            Stmt::Multi(g) => g.as_slice(),
            _ => std::slice::from_ref(s),
        };
        out.extend(
            group
                .iter()
                .filter(|d| matches!(d, Stmt::LetDecl { name, is_var: false, .. } if name == n)),
        );
    };
    let mut here = Vec::new();
    let mut entered = false;
    for s in list {
        lexical(s, &mut here);
        if entered || matches!(s, Stmt::FnDecl { .. }) || !stmt_contains(ast, s, at) {
            continue;
        }
        entered = true;
        let mut inner = None;
        for_each_nested_list(s, &mut |l| {
            if inner.is_none() && l.iter().any(|t| stmt_contains(ast, t, at)) {
                inner = lexical_decls(ast, l, at, n);
            }
        });
        if inner.is_some() {
            return inner;
        }
        // a `for (let …)` head scopes over the loop's body
        if let Stmt::For { init: Some(i), .. } = s {
            let mut head = Vec::new();
            lexical(i, &mut head);
            if !head.is_empty() {
                return Some(head);
            }
        }
    }
    (!here.is_empty()).then_some(here)
}

/// Every lifted closure's creation site, the first in program order
/// when there are several.
fn closure_sites(ast: &Ast) -> HashMap<&str, Site<'_>> {
    let mut out = HashMap::new();
    for s in &ast.stmts {
        let (creator, body) = match s {
            Stmt::FnDecl { name, body, .. } => (Some(name.as_str()), body.as_slice()),
            _ => (None, std::slice::from_ref(s)),
        };
        for s in body {
            visit_stmt_exprs(s, &mut |e| {
                each_expr(ast, e, &mut |at| {
                    if let Expr::Closure { fn_name, captures } = ast.get_expr(at) {
                        out.entry(fn_name.as_str()).or_insert(Site {
                            at,
                            creator,
                            captures,
                        });
                    }
                })
            });
        }
    }
    out
}

fn each_expr(ast: &Ast, eid: ExprId, f: &mut dyn FnMut(ExprId)) {
    f(eid);
    visit_expr_children(ast, eid, &mut |c| each_expr(ast, c, f));
}

fn stmt_contains(ast: &Ast, s: &Stmt, at: ExprId) -> bool {
    let mut found = false;
    visit_stmt_exprs(s, &mut |e| {
        if !found {
            each_expr(ast, e, &mut |x| found |= x == at);
        }
    });
    found
}

fn is_lifted(params: &[Param]) -> bool {
    params.first().is_some_and(|p| p.name == "__env")
}

/// The names `body` returns (`return x`) that nothing in the closure
/// binds at that return: reads of a capture.
fn free_returns<'a>(ast: &'a Ast, params: &[Param], body: &[Stmt]) -> Vec<&'a str> {
    let mut rets = Vec::new();
    each_return_ident(ast, body, &mut |e, n| rets.push((e, n)));
    if rets.is_empty() {
        return Vec::new();
    }
    let mut own: HashSet<&str> = params.iter().map(|p| p.name.as_str()).collect();
    for_each_let(body, &mut |s| {
        if let Stmt::LetDecl { name, .. } = s {
            own.insert(name.as_str());
        }
    });
    let bound = |e: ExprId, n: &str| {
        params.iter().any(|p| p.name == n)
            || lexical_decls(ast, body, e, n).is_some()
            || !var_decls(body, n).is_empty()
    };
    (rets.into_iter())
        .filter(|&(e, n)| !own.contains(n) || !bound(e, n))
        .map(|(_, n)| n)
        .collect()
}

/// Every `return x` of a bare name in `body`, outside nested functions.
fn each_return_ident<'a>(ast: &'a Ast, body: &[Stmt], f: &mut dyn FnMut(ExprId, &'a str)) {
    for s in body {
        match s {
            Stmt::FnDecl { .. } => {}
            Stmt::Return(Some(e)) => {
                if let Expr::Ident(n) = ast.get_expr(*e) {
                    f(*e, n);
                }
            }
            _ => for_each_nested_list(s, &mut |l| each_return_ident(ast, l, f)),
        }
    }
}

/// The `var` declarations of `n` anywhere in `body`.
fn var_decls<'a>(body: &'a [Stmt], n: &str) -> Vec<&'a Stmt> {
    let mut out = Vec::new();
    for_each_let(body, &mut |s| {
        if matches!(s, Stmt::LetDecl { name, is_var: true, .. } if name == n) {
            out.push(s);
        }
    });
    out
}

/// Every statement of `body`, nested blocks included, outside nested functions.
fn for_each_let<'a>(body: &'a [Stmt], f: &mut dyn FnMut(&'a Stmt)) {
    for s in body {
        if matches!(s, Stmt::FnDecl { .. }) {
            continue;
        }
        f(s);
        for_each_nested_list(s, &mut |inner| for_each_let(inner, f));
    }
}

//! Whether widening an array an element store hands an `any` value
//! asks for another round at all.
//!
//! A `string[]` the width pass already finds escaping into the `any`
//! world is built as an array of values of any kind, in every copy of
//! its function the mono pass made. When it is read only where its
//! element type changes no type the check gives (the receiver of a
//! `push`, which answers a number, or of a `join`, which answers a
//! string, and another binding holding the same array), respelling it
//! `any[]` hands the next round the program this one checked: the same
//! types, the same layout, nothing more to ask. The widening is kept
//! and applies with any later round; it asks for none of its own.

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, Expr, ExprId, Stmt};
use crate::check_entry::Round;
use crate::num_width::{SlotKey, WidthTable};

/// A round's width table, and the specialized program it was read off.
#[derive(Clone, Copy)]
pub(in crate::check_entry) struct Laid<'a> {
    widths: &'a WidthTable,
    mono: &'a Ast,
}

impl<'a> Laid<'a> {
    pub(in crate::check_entry) fn of(round: &'a Round) -> Self {
        let mono = &round.0.5;
        Laid {
            widths: &mono.widths,
            mono: &mono.mono_ast,
        }
    }
}

/// Whether the array the declarations `held` (by initializer) hold
/// escapes into the `any` world in every copy of each one's function,
/// and is read by name only where its element type changes nothing.
pub(super) fn settled(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    held: &HashSet<ExprId>,
    laid: Laid<'_>,
) -> bool {
    let owners = owners(ast);
    let mut names: HashSet<&str> = HashSet::new();
    let mut fns: Option<HashSet<&str>> = Some(HashSet::new());
    for d in held {
        let Some(&(name, owner)) = owners.get(d) else {
            return false;
        };
        names.insert(name);
        match (owner, fns.as_mut()) {
            (Some(f), Some(fs)) => {
                fs.insert(f);
            }
            _ => fns = None,
        }
        let keys: Vec<SlotKey> = match owner {
            None => vec![SlotKey::Global(name.to_string())],
            Some(f) => (copies(laid.mono, f))
                .map(|n| SlotKey::Local(n.to_string(), name.to_string()))
                .collect(),
        };
        if keys.is_empty() || !keys.iter().all(|k| laid.widths.slot_escapes_any(k)) {
            return false;
        }
    }
    inert_reads(ast, uses, held, (&names, fns.as_ref()))
}

/// Each declaration of `ast` (by initializer) with its name, and the
/// function it is declared in: `None` for one at the top level of the
/// program itself. A declaration in a block of the top level is left
/// out: no slot key is known for it here.
fn owners(ast: &Ast) -> HashMap<ExprId, (&str, Option<&str>)> {
    let mut out = HashMap::new();
    for s in &ast.stmts {
        match s {
            Stmt::FnDecl { name: f, body, .. } => {
                let mut stack: Vec<&Stmt> = body.iter().collect();
                while let Some(s) = stack.pop() {
                    if let Stmt::LetDecl { name, init, .. } = s {
                        out.insert(*init, (name.as_str(), Some(f.as_str())));
                    }
                    crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
                }
            }
            Stmt::LetDecl { name, init, .. } => {
                out.insert(*init, (name.as_str(), None));
            }
            _ => {}
        }
    }
    out
}

/// The functions of the specialized program `mono` that are `f` or a
/// copy the mono pass made of it.
fn copies<'a>(mono: &'a Ast, f: &'a str) -> impl Iterator<Item = &'a str> {
    mono.stmts.iter().filter_map(move |s| match s {
        Stmt::FnDecl { name, .. } if origin(mono, name) == f => Some(name.as_str()),
        _ => None,
    })
}

/// The declaration a function of `mono` copies: back through the
/// any-widened clones of lifted bodies, then the specialization suffix.
fn origin<'a>(mono: &'a Ast, mut n: &'a str) -> &'a str {
    while let Some(o) = mono.widen_clone_origin.get(n) {
        n = o;
    }
    n.split("$$").next().unwrap_or(n)
}

/// Whether every read by name of an array one of `held` holds is the
/// receiver of a `push` or a `join`, or hands it to another of them;
/// none of them captured by a closure, none of their `names` read
/// without resolving elsewhere than in such a position, in the
/// functions `fns` they are declared in (anywhere, for a binding of
/// the top level).
fn inert_reads(
    ast: &Ast,
    uses: &HashMap<ExprId, HashSet<ExprId>>,
    held: &HashSet<ExprId>,
    (names, fns): (&HashSet<&str>, Option<&HashSet<&str>>),
) -> bool {
    let mut inert: HashSet<ExprId> = held.clone();
    for e in &ast.exprs {
        match e {
            Expr::Call { callee, .. } => {
                if let Expr::Member { obj, name } = ast.get_expr(*callee)
                    && matches!(name.as_str(), "push" | "join")
                {
                    inert.insert(*obj);
                }
            }
            Expr::Assign { target, value } => {
                if uses.get(target).is_some_and(|d| d.is_subset(held)) {
                    inert.insert(*target);
                    inert.insert(*value);
                }
            }
            Expr::Closure { captures, .. }
                if captures.iter().any(|c| names.contains(c.as_str())) =>
            {
                return false;
            }
            _ => {}
        }
    }
    let within = fns.map(|fs| bodies(ast, fs));
    (ast.exprs.iter().enumerate()).all(|(i, e)| {
        let Expr::Ident(n) = e else {
            return true;
        };
        let id = ExprId(i as u32);
        match uses.get(&id) {
            Some(d) => d.is_disjoint(held) || inert.contains(&id),
            None => {
                !names.contains(n.as_str())
                    || inert.contains(&id)
                    || within.as_ref().is_some_and(|w| !w.contains(&id))
            }
        }
    })
}

/// The expressions the bodies of the functions `fns` evaluate.
fn bodies(ast: &Ast, fns: &HashSet<&str>) -> HashSet<ExprId> {
    use crate::ast::desugar_async_sm_walk::{visit_expr_children, visit_stmt_exprs};
    let mut out = HashSet::new();
    let mut work: Vec<ExprId> = Vec::new();
    for s in &ast.stmts {
        if let Stmt::FnDecl { name, body, .. } = s
            && fns.contains(name.as_str())
        {
            for b in body {
                visit_stmt_exprs(b, &mut |e| work.push(e));
            }
        }
    }
    while let Some(e) = work.pop() {
        if out.insert(e) {
            visit_expr_children(ast, e, &mut |c| work.push(c));
        }
    }
    out
}

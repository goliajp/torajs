//! SuperProperty in OBJECT-LITERAL methods — §10.2.4 gives a method
//! shorthand a [[HomeObject]] (the literal itself), so `super.x`
//! inside it reads off GetPrototypeOf(home) (§13.3.7 GetSuperBase,
//! re-evaluated per access — `Object.setPrototypeOf(obj, …)` after
//! the definition changes what `super` sees, and the t262 family
//! asserts exactly that).
//!
//! The parser encodes these sites off the `__superbase__` /
//! `__supercall__<m>` markers (primary_new_super; SuperProperty is
//! legal in a method, its parameter defaults included, per §15.4.1).
//! The class desugar consumes the markers inside class bodies; this
//! pass claims the object literals' and leaves everything else loud:
//!
//!   The literal is stored to a home binding the methods capture. A
//!   literal that initializes a declaration (`let/var/const obj = {
//!   m() { … super.x … } }`) keeps its declaration as written and the
//!   home is assigned right after it; a literal anywhere else
//!   (`B.prototype = { … }`, `({ … }).m()`, an argument) becomes
//!   `(home = (slot = { … }), slot)`, with both declared just before
//!   the statement that evaluates it — once per evaluation, which is
//!   what a literal inside a loop body or a function needs. The slot's
//!   declaration holds the literal only to type it, so the sequence
//!   answers the literal's own type; answering the `any` home would
//!   cost the literal its layout wherever it is used. Every site
//!   becomes one receiver-aware kernel off
//!   `Object.getPrototypeOf(home)` (see `super_home_sites`).
//!
//!   The receiver those kernels carry is `__this`, the spelling
//!   `desugar_classes` pass 2 has already given every method-body
//!   `this` by the time this pass runs. It is the CALL SITE's
//!   receiver, so a method pulled off the literal and invoked against
//!   something else still reads its super base off the fixed home and
//!   its `this` off the call.
//!
//!   An `async` or generator method is hoisted out of the literal at
//!   parse time and turned into a state machine before this pass runs,
//!   so its sites are claimed earlier, by [`desugar_objlit_super_early`].
//!
//!   left loud (marker → unknown ident, same posture as the class
//!   pass): `super.m?.()`; a literal in a loop header (`while`, `for`
//!   test or update — one binding would serve every evaluation); and a
//!   method whose body nests ANOTHER literal-with-method that still
//!   holds markers — the inner method's markers belong to the inner
//!   home, and rewriting them against the outer one would be the
//!   silent wrong this table exists to prevent.

use std::collections::HashMap;

use super::desugar_with::walk;
use super::super_collect_prop::home_sites::{Home, HomeSites, Recv, rewrite};
use super::{Ast, Expr, ExprId, Param, Stmt};

mod hoisted;
mod home;

pub use hoisted::desugar_objlit_super_early;
// the same site rewrite, for a class generator method's hoisted body
pub(crate) use super::super_collect_prop::home_sites::{
    GEN_HOME_MARKER, GEN_HOME_PARAM, gen_method_super,
};

pub fn desugar_objlit_super(ast: &mut Ast) {
    // the parser's markers are the only way a site exists; a program
    // without one has nothing to claim
    if !ast.exprs.iter().any(is_marker_ident) {
        return;
    }
    let mut cx = Claim {
        counter: 0,
        prefix: "__home_",
        recv: Recv::Ident("__this"),
        hoisted: HashMap::new(),
        caller_declares: None,
    };
    let mut stmts = std::mem::take(&mut ast.stmts);
    for s in stmts.iter_mut() {
        process_stmt(ast, s, &mut cx);
    }
    ast.stmts = stmts;
}

fn is_marker_ident(e: &Expr) -> bool {
    matches!(e, Expr::Ident(n) if n.starts_with("__super") && (n == "__superbase__" || n.starts_with("__supercall__")))
}

/// What one claim run shares: the home names it mints, the receiver
/// spelling of the methods' `this`, and the bodies of the methods the
/// parser hoisted out of their literals (empty in the late pass).
pub(super) struct Claim {
    counter: u32,
    prefix: &'static str,
    recv: Recv<'static>,
    hoisted: HashMap<String, (Vec<Param>, Vec<Stmt>)>,
    /// `Some` = the homes are collected here, for the caller to declare
    /// in the program's own list (a hoisted method reads top-level
    /// bindings only), each with the literal stored into it when the
    /// store is an assignment (`home::store_in`); `None` = each is
    /// declared where its literal runs.
    caller_declares: Option<Vec<(String, Option<ExprId>)>>,
}

impl Claim {
    /// `true` = `home` is left for the caller to declare.
    fn left_to_caller(&mut self, home: &str, stored: Option<ExprId>) -> bool {
        self.caller_declares
            .as_mut()
            .map(|v| v.push((home.to_string(), stored)))
            .is_some()
    }
}

fn process_stmt(ast: &mut Ast, s: &mut Stmt, cx: &mut Claim) {
    // a function expression's body is a statement list of its own: its
    // literals are claimed there, before any literal around it
    for arrow in walk::arrow_nodes(ast, s) {
        let Expr::ArrowFn { body, .. } = &mut ast.exprs[arrow.0 as usize] else {
            continue;
        };
        let mut body = std::mem::take(body);
        for st in body.iter_mut() {
            process_stmt(ast, st, cx);
        }
        if let Expr::ArrowFn { body: slot, .. } = &mut ast.exprs[arrow.0 as usize] {
            *slot = body;
        }
    }
    if claim_in_place(ast, s, cx) {
        return;
    }
    for child in walk::stmt_children(s) {
        process_stmt(ast, child, cx);
    }
}

/// Claim the literals `s` evaluates itself (not those of a nested
/// statement): a declaration's own literal first, then every literal
/// in its expressions. `true` = `s` was a claimed declaration, which
/// owns no further statement worth a walk.
pub(super) fn claim_in_place(ast: &mut Ast, s: &mut Stmt, cx: &mut Claim) -> bool {
    if let Some((declared, literal)) = home::literal_site(ast, s)
        && let Some(home) = claim_literal(ast, literal, cx)
    {
        let declare = !cx.left_to_caller(&home, None);
        home::bind_after(ast, s, (home, declare), declared);
        return true;
    }
    let roots = match s {
        // one binding would serve every evaluation of a loop header
        Stmt::While { .. } | Stmt::DoWhile { .. } | Stmt::For { .. } => Vec::new(),
        // a typed `var`'s head declaration only types the slot; the
        // literal runs at the assignment left where it was written
        Stmt::LetDecl { init, .. } if ast.type_only_inits.contains(init) => Vec::new(),
        _ => walk::stmt_exprs(s),
    };
    let mut literals = Vec::new();
    for r in roots {
        literals_in(ast, r, &mut literals);
    }
    let returned = match s {
        Stmt::Return(Some(e)) => Some(*e),
        _ => None,
    };
    let mut homes = Vec::new();
    for lit in literals {
        if let Some(home) = claim_literal(ast, lit, cx) {
            if returned == Some(lit) {
                let declare = !cx.left_to_caller(&home, None);
                home::bind_returned(ast, s, (home, declare), lit);
                continue;
            }
            let stored = home::store_in(ast, lit, &home);
            if !cx.left_to_caller(&home, Some(stored)) {
                homes.push((home, stored));
            }
        }
    }
    if !homes.is_empty() {
        home::declare_before(ast, s, homes);
    }
    false
}

/// The object literals under `eid`, outermost first, without entering
/// a function body.
fn literals_in(ast: &Ast, eid: ExprId, out: &mut Vec<ExprId>) {
    match ast.get_expr(eid) {
        Expr::ArrowFn { .. } => return,
        Expr::ObjectLit { .. } => out.push(eid),
        _ => {}
    }
    for c in walk::expr_children(ast, eid) {
        literals_in(ast, c, out);
    }
}

/// Rewrite the literal's super sites against a fresh home binding.
/// `Some(name)` = at least one site was rewritten and the caller must
/// store the literal into that binding; `None` = nothing claimed (no
/// marker, or the nested-literal bail), the literal stays as written.
fn claim_literal(ast: &mut Ast, objlit: ExprId, cx: &mut Claim) -> Option<String> {
    let Expr::ObjectLit { fields } = ast.get_expr(objlit) else {
        return None;
    };
    let mut sites = HomeSites::default();
    // the early pass claims only a literal one of whose hoisted methods
    // holds a site; the late pass owns the rest, with its receiver
    if !cx.hoisted.is_empty() {
        for (_, v) in fields {
            if let Expr::Ident(n) = ast.get_expr(*v)
                && let Some((params, body)) = cx.hoisted.get(n)
            {
                sites.survey(ast, params, body);
            }
        }
        if sites.is_empty() {
            return None;
        }
    }
    for (_, v) in fields {
        if ast.objlit_method_exprs.contains(v)
            && let Expr::ArrowFn { params, body, .. } = ast.get_expr(*v)
        {
            sites.survey(ast, params, body);
        }
    }
    if sites.nested_home || sites.is_empty() {
        return None;
    }
    let home = format!("{}{}", cx.prefix, cx.counter);
    cx.counter += 1;
    rewrite(ast, sites, &Home(&home), &cx.recv);
    Some(home)
}

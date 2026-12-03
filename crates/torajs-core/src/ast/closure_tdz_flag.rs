//! §8.1.1.1 step 4 — the temporal dead zone a CLOSURE can reach, in
//! every ordinary statement list: a function value that reads a `let` /
//! `const` and may be called before the declaration has run.
//!
//! ```text
//! const x = (() => x)();              // ReferenceError
//! const o = { v: (() => o)() };       // ReferenceError
//! const f = () => y; f(); let y = 1;  // ReferenceError
//! ```
//!
//! tr answered `null`, an unknown-any tag, or `object` for these, or
//! refused the program outright — the closure read the binding's box
//! (or its data global) before anything was stored in it. The static
//! rule (`tdz_reads`) cannot help: a closure reads whenever it is
//! CALLED, which no statement order settles.
//!
//! The mechanism is the generator machine's (`desugar_generators_tdz`
//! documents it and `desugar_generators_tdz_flag` implements the site
//! walk and rewrite this pass reuses): the binding gets a runtime
//! initialised-flag, the "uninitialized" marker an engine keeps in the
//! binding slot, and each risky read becomes
//! `(__tdzcN_x ? undefined : <raise>, x)`. The flag is declared just
//! before the first statement holding a risky site and set right after
//! the declaration, both inside a transparent `Multi` so no index of
//! the list moves.
//!
//! What this pass adds is WHEN a flag is not needed, because the
//! shapes it would otherwise tax are the hot ones — a recursive arrow,
//! a pair of mutually recursive arrows, an object literal of methods
//! that name the object. A closure can only run if something calls it,
//! so a site is safe when nothing between the closure's creation and
//! the end of the declaration can run user code: every statement from
//! the one writing the closure through the declaration itself is
//! INERT — a function declaration, or a binding / assignment whose
//! value is built only from literals, arrows, and arrays / object
//! literals of those. Identifiers are not inert: a read of a global
//! object accessor runs a getter.
//!
//! A `function` declaration standing in the list is hoisted: its
//! creation point is the top of the list, so a call ahead of the
//! declaration reaches its body while the binding is dead
//! (`function f() { return typeof x } f(); let x = 1`). Flagging every
//! later binding such a function reads would tax what is usually a hot
//! function, so the pass first settles which functions a call before
//! the declaration can reach — by name from the statements ahead of
//! it and from the declaration's own initializer, then through the
//! bodies of the functions reached and the closures they hold — and
//! flags the reads of those alone (`reachable_fns`). A function only
//! ever called after the declaration keeps its plain read. The flag
//! of a named-function site is declared ahead of the list's first
//! statement that can run. A switch CaseBlock's own bindings are
//! settled by `switch_tdz_flag`.

use super::class_globals_shadow_decls::is_class_expr_synth;
use super::desugar_generators_tdz_flag::{
    Site, collect_sites_expr, collect_sites_stmt, rewrite_sites,
};
use super::{Ast, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;

mod descend;
mod reach;
pub(super) mod var_flag;
use descend::descend;
use reach::{first_runnable, reachable_fns};

/// Entry — every statement list of the program, outer lists first so a
/// closure body is still in the arena while the list around it scans.
pub fn flag_closure_tdz(ast: &mut Ast) {
    let mut counter = 0usize;
    let mut stmts = std::mem::take(&mut ast.stmts);
    flag_list(ast, &mut stmts, &mut counter);
    let bound = super::var_hoist::script_bound_names(ast, &stmts);
    var_flag::flag_vars(ast, &mut stmts, &bound, &mut counter);
    ast.stmts = stmts;
}

/// One statement list, its hoisted named functions included
/// (`reachable_fns`). In a function expression or arrow body a flagged
/// declaration reads the flag, a local of that body, so
/// `desugar_capturing_nested_fns` turns it into a closure capturing it.
fn flag_list(ast: &mut Ast, stmts: &mut Vec<Stmt>, counter: &mut usize) {
    let mut paths: Vec<Vec<usize>> = Vec::new();
    flat_paths(stmts, &mut Vec::new(), &mut paths);
    let inert: Vec<bool> = paths
        .iter()
        .map(|p| stmt_inert(ast, at(stmts, p)))
        .collect();
    let mut decls: Vec<(usize, String)> = Vec::new();
    let mut heads: Vec<(usize, String)> = Vec::new();
    for j in 0..paths.len() {
        let Some((name, init, own_scope)) = binding_of(ast, at(stmts, &paths[j])) else {
            continue;
        };
        // A minted name is initialized before anything reads it —
        // except the entry's own `export default` binding
        // (`__nsdefault_entry`): the entry's namespace names it from
        // the program's head, and a closure reading `ns.default`
        // (rewritten to the binding) before the export runs is in
        // its dead zone like any user `const`. A class expression's
        // synth is read from its own heritage.
        if name.starts_with("__")
            && !name.starts_with("__nsdefault_")
            && !is_class_expr_synth(&name)
        {
            continue;
        }
        let (sites, first) = collect_sites(ast, stmts, &paths, &inert, j, (&name, init, own_scope));
        if sites.is_empty() {
            continue;
        }
        *counter += 1;
        let flag = format!("__tdzc{}_{name}", *counter);
        rewrite_sites(ast, sites, &name, &flag);
        decls.push((j, flag.clone()));
        heads.push((first, flag));
    }
    for (j, flag) in decls {
        let target = ast.add_expr(Expr::Ident(flag));
        let value = ast.add_expr(Expr::Bool(true));
        let set = Stmt::Expr(ast.add_expr(Expr::Assign { target, value }));
        wrap(at_mut(stmts, &paths[j]), |s| vec![s, set]);
    }
    for (i, flag) in heads {
        let init = ast.add_expr(Expr::Bool(false));
        let decl = Stmt::LetDecl {
            mutable: true,
            name: flag,
            type_ann: Some(kw::boolean()),
            init,
            is_var: false,
        };
        wrap(at_mut(stmts, &paths[i]), |s| vec![decl, s]);
    }
    for s in stmts.iter_mut() {
        descend(ast, s, counter);
    }
    splice_class_multis(stmts);
}

/// The binding a list statement creates and the expression evaluated
/// while it is dead, or `None` for a statement this pass leaves alone.
/// `own_scope` marks a named class expression whose heritage reads its
/// own name.
fn binding_of(ast: &Ast, s: &Stmt) -> Option<(String, Option<ExprId>, bool)> {
    // A class declaration's binding is created with the scope and
    // initialized by the declaration exactly like a `let`
    // (§8.1.1.1 step 4; §16.1.7 step 16). What it evaluates while
    // the binding is dead is its heritage (§15.7.14 steps 3-8),
    // which a named class expression evaluates with its own name
    // bound: until the self-name pass renames them, its heritage
    // spells reads of that binding with the source's name. That name
    // is bound in the class scope alone: a statement ahead of the
    // class, or a function the heritage calls, reading the same name
    // reads the outer binding, so only the heritage is scanned.
    let (name, init, own_scope) = match s {
        Stmt::LetDecl { name, init, .. } if ast.var_without_dead_zone(name, *init) => return None,
        Stmt::LetDecl {
            name,
            init,
            is_var: false,
            ..
        } => (name.clone(), Some(*init), false),
        Stmt::ClassDecl { name, parent, .. } => match ast.class_own_display_name(name) {
            Some(own) if is_class_expr_synth(name) => {
                let spelled = parent.is_some_and(|p| {
                    let mut here = Vec::new();
                    collect_sites_expr(ast, p, own, false, false, &mut here);
                    !here.is_empty()
                });
                (
                    if spelled { own } else { name }.to_string(),
                    *parent,
                    spelled,
                )
            }
            _ => (name.clone(), *parent, false),
        },
        _ => return None,
    };
    Some((name, init, own_scope))
}

/// The risky reads of `name`, declared at flat index `j`, and the index
/// ahead of which its flag is declared: closures written ahead of the
/// declaration, its own initializer, and the hoisted functions a call
/// before it can reach.
fn collect_sites(
    ast: &Ast,
    stmts: &[Stmt],
    paths: &[Vec<usize>],
    inert: &[bool],
    j: usize,
    (name, init, own_scope): (&str, Option<ExprId>, bool),
) -> (Vec<Site>, usize) {
    let mut sites: Vec<Site> = Vec::new();
    let mut first = j;
    if !own_scope {
        for i in 0..j {
            let mut here = Vec::new();
            collect_sites_stmt(ast, at(stmts, &paths[i]), name, false, false, &mut here);
            if !here.is_empty() && !inert[i..=j].iter().all(|b| *b) {
                first = first.min(i);
                sites.extend(here);
            }
        }
    }
    if let Some(init) = init {
        let mut here = Vec::new();
        collect_sites_expr(ast, init, name, false, false, &mut here);
        if !here.is_empty() && !inert[j] {
            sites.extend(here);
        }
    }
    let reach = if own_scope {
        Vec::new()
    } else {
        reachable_fns(ast, stmts, paths, j, init)
    };
    for g in reach {
        let mut here = Vec::new();
        collect_sites_stmt(ast, at(stmts, &paths[g]), name, false, true, &mut here);
        if !here.is_empty() {
            sites.extend(here);
            first = first.min(first_runnable(stmts, paths));
        }
    }
    (sites, first)
}

/// A `Multi` this pass wrapped around a class declaration is spliced
/// back into the list: `Multi` is a transparent sequence, but the
/// class passes downstream find their declarations by scanning the
/// list itself (`desugar_classes_index`), and a class left inside one
/// is never desugared — its name then resolves to nothing. Only those:
/// flattening every `Multi` regrouped the destructuring desugar's
/// statements and moved the checker's inference on them.
fn splice_class_multis(stmts: &mut Vec<Stmt>) {
    fn holds_class(s: &Stmt) -> bool {
        match s {
            Stmt::ClassDecl { .. } => true,
            Stmt::Multi(v) => v.iter().any(holds_class),
            _ => false,
        }
    }
    let mut i = 0;
    while i < stmts.len() {
        if matches!(&stmts[i], Stmt::Multi(v) if v.iter().any(holds_class)) {
            let Stmt::Multi(v) = std::mem::replace(&mut stmts[i], Stmt::Multi(Vec::new())) else {
                unreachable!("matched Multi above");
            };
            stmts.splice(i..i + 1, v);
            continue;
        }
        i += 1;
    }
}

/// Index paths through `Multi` groups: the list is scanned as the one
/// scope it is without being restructured.
pub(super) fn flat_paths(stmts: &[Stmt], prefix: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
    for (i, s) in stmts.iter().enumerate() {
        prefix.push(i);
        match s {
            Stmt::Multi(inner) => flat_paths(inner, prefix, out),
            _ => out.push(prefix.clone()),
        }
        prefix.pop();
    }
}

pub(super) fn at<'a>(stmts: &'a [Stmt], path: &[usize]) -> &'a Stmt {
    let s = &stmts[path[0]];
    match (s, path.len()) {
        (_, 1) => s,
        (Stmt::Multi(inner), _) => at(inner, &path[1..]),
        _ => unreachable!("flat path descends only through Multi"),
    }
}

pub(super) fn at_mut<'a>(stmts: &'a mut [Stmt], path: &[usize]) -> &'a mut Stmt {
    if path.len() == 1 {
        return &mut stmts[path[0]];
    }
    match &mut stmts[path[0]] {
        Stmt::Multi(inner) => at_mut(inner, &path[1..]),
        _ => unreachable!("flat path descends only through Multi"),
    }
}

/// Replace `s` in place by a `Multi` holding what `f` makes of it. A
/// statement wrapped once is found again by the same path, so a second
/// wrap nests.
pub(super) fn wrap(s: &mut Stmt, f: impl FnOnce(Stmt) -> Vec<Stmt>) {
    let orig = std::mem::replace(s, Stmt::Multi(Vec::new()));
    *s = Stmt::Multi(f(orig));
}

/// Can running this statement call a closure? `true` only when it
/// provably cannot.
pub(super) fn stmt_inert(ast: &Ast, s: &Stmt) -> bool {
    match s {
        Stmt::FnDecl { .. } | Stmt::TypeDecl { .. } => true,
        Stmt::LetDecl { init, .. } | Stmt::Expr(init) => expr_inert(ast, *init),
        _ => false,
    }
}

pub(super) fn expr_inert(ast: &Ast, eid: ExprId) -> bool {
    match ast.get_expr(eid) {
        Expr::Number(_)
        | Expr::String(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::BigInt { .. }
        | Expr::Uninit
        | Expr::Elision
        | Expr::ArrowFn { .. } => true,
        Expr::Array(items) => items.iter().all(|e| expr_inert(ast, *e)),
        // A `__`-prefixed key is a sentinel for a spread, a computed
        // key, or an accessor — shapes that can run code.
        Expr::ObjectLit { fields } => fields
            .iter()
            .all(|(k, e)| !k.lossy().starts_with("__") && expr_inert(ast, *e)),
        Expr::Assign { target, value } => {
            matches!(ast.get_expr(*target), Expr::Ident(_) | Expr::UndefSlot(_))
                && expr_inert(ast, *value)
        }
        _ => false,
    }
}

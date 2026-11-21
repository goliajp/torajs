//! §16.2.1.5.3 / §9.1.1.1.6 — a `let` / `const` of a module only an
//! import() reaches whose initialization runs at that import
//! (`Ast::deferred_inits`) is in its dead zone until then.
//!
//! The binding keeps its typed top-level slot. The module's
//! evaluation function runs its initializing writes in source order,
//! so one counter per evaluation function tells them all apart: this
//! pass declares it `0` at the program's head (`__dyninit_<x>` after
//! the function's first binding, under a name nothing else spells,
//! `flag_name`) and sets it to `k` right after the function's `k`-th
//! write. A write whose initializer throws leaves it below every later
//! binding. Every other reference to a binding initialized `k`-th goes
//! through `counter >= k` (`guard`) — anywhere in the program, by scope
//! and not by spelling — except what follows the initializing write in
//! the evaluation function, which runs only once it has. The
//! initializer itself, which the top-level declaration keeps for its
//! type, is not code of the top level, and runs where the write is.

use std::collections::HashMap;

use crate::ast::closure_tdz_flag::wrap;
use crate::ast::desugar_generators_tdz_flag::Site;
use crate::ast::desugar_with::walk::stmt_children;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};

mod flag_name;
mod guard;
mod scalar;
mod sites;
use flag_name::FlagNames;
pub use flag_name::is_dyn_init_raise_fn;
use guard::Gate;
use sites::{Init, Sites};

pub fn flag_dyn_init_tdz(ast: &mut Ast) {
    if ast.deferred_inits.is_empty() {
        return;
    }
    // a typed `var` has no dead zone (§16.2.1.6.4 binds it to undefined at
    // instantiation): a pointer-shaped slot holds its width's undefined cell
    // until the import writes it (`var_undef_seeded`), and a `number` /
    // `boolean` one, with no such cell, follows `scalar`, as does one a
    // namespace object names, its slot seeded all the same
    let scalars = scalar::scalar_vars(ast);
    let seeded: Vec<String> = (ast.deferred_inits.keys())
        .filter(|n| {
            ast.deferred_var(n)
                && scalars
                    .get(*n)
                    .is_none_or(|k| matches!(k, scalar::Kind::Cell))
        })
        .cloned()
        .collect();
    ast.var_undef_seeded.extend(seeded);
    let (writes, unrun) = dead_zone_bindings(ast, &scalars);
    if writes.is_empty() && unrun.is_empty() {
        return;
    }
    // the unrun bindings follow the written ones, with no write
    let names: Vec<String> = writes.iter().map(|w| w.0.clone()).chain(unrun).collect();
    let write_ids: Vec<ExprId> = writes.iter().map(|w| w.1).collect();
    let mut stmts = std::mem::take(&mut ast.stmts);
    // every top-level statement, not only those up to the write
    let (mut found, found_writes, at) = Sites::new(ast, &names, &write_ids).walk(&stmts);
    // a namespace literal's field over one is a cell (`flag_ns_tdz`), and
    // so is one over a `number` / `boolean` var: the literal is built at
    // program start, so a read there would copy the slot before the import
    let mut cells = super::deferred_cell_fields(ast);
    cells.extend(
        ast.ns_binding_fields
            .iter()
            .copied()
            .filter(|v| matches!(ast.get_expr(*v), Expr::Ident(n) if scalars.contains_key(n))),
    );
    for sites in found.iter_mut() {
        sites.retain(|s| !matches!(s, Site::Read(e) if cells.contains(e)));
    }
    let mut fresh = FlagNames::of(ast, &stmts);
    let raise = fresh.fresh_raise();
    let on_ns = |n: &String| {
        (ast.ns_binding_fields.iter()).any(|v| matches!(ast.get_expr(*v), Expr::Ident(x) if x == n))
    };
    let plans: Vec<Option<scalar::Plan>> = (names.iter().enumerate())
        .map(|(i, n)| {
            let kind = *scalars.get(n)?;
            Some(scalar::plan(
                kind,
                (i, n, on_ns(n).then(|| super::ns_var_flag(ast, n))),
                &found[i],
                &found_writes,
                &mut fresh,
            ))
        })
        .collect();
    // one counter per evaluation function, named after its first write,
    // and one no write sets for the bindings whose write never runs
    let mut counters: Vec<(usize, String)> = Vec::new();
    let mut inits: Vec<Init> = Vec::with_capacity(names.len());
    for (i, init) in at.into_iter().enumerate() {
        let init = match init {
            Some(init) => init,
            None if i < write_ids.len() => {
                panic!("dyn_init_tdz: no evaluation function writes `{}`", names[i])
            }
            None => Init {
                top: usize::MAX,
                ordinal: 1,
            },
        };
        if init.ordinal == 1 && !counters.iter().any(|(t, _)| *t == init.top) {
            counters.push((init.top, fresh.fresh(&names[i])));
        }
        inits.push(init);
    }
    let gates: Vec<Gate<'_>> = inits
        .iter()
        .map(|init| Gate {
            counter: &counters
                .iter()
                .find(|(t, _)| *t == init.top)
                .expect("dyn_init_tdz: a write's function has no first write")
                .1,
            ordinal: init.ordinal,
            raise: &raise,
        })
        .collect();
    let all = found
        .into_iter()
        .enumerate()
        .flat_map(|(i, v)| v.into_iter().map(move |s| (i, s)));
    for (i, site) in all.chain(found_writes) {
        match &plans[i] {
            Some(plan) => scalar::rewrite(ast, plan, site, &names[i], &gates[i]),
            None => guard::rewrite(ast, site, &names[i], &gates[i]),
        }
    }
    let mut sets: HashMap<ExprId, Stmt> = HashMap::new();
    for (i, ((write, init), gate)) in write_ids.iter().zip(&inits).zip(&gates).enumerate() {
        let target = ast.add_expr(Expr::Ident(gate.counter.to_string()));
        let value = ast.add_expr(Expr::Number(f64::from(init.ordinal)));
        let set = Stmt::Expr(ast.add_expr(Expr::Assign { target, value }));
        let set = match plans[i].as_ref().and_then(|p| scalar::after_init(ast, p)) {
            Some(more) => Stmt::Multi(vec![set, more]),
            None => set,
        };
        sets.insert(*write, set);
    }
    for (i, plan) in plans.iter().enumerate() {
        if matches!(plan, Some(scalar::Plan::Seeded)) {
            scalar::seed(ast, &mut stmts, &names[i]);
        }
    }
    for s in stmts.iter_mut() {
        if sets.is_empty() {
            break;
        }
        set_after(s, &mut sets);
    }
    assert!(sets.is_empty(), "dyn_init_tdz: a counter set has no place");
    let raise = guard::raise_decl(ast, &raise);
    let flags: Vec<Stmt> = (plans.iter().flatten())
        .filter_map(|p| scalar::head(ast, p))
        .collect();
    let heads: Vec<Stmt> = counters
        .into_iter()
        .map(|(_, counter)| {
            let init = ast.add_expr(Expr::Number(0.0));
            Stmt::LetDecl {
                mutable: true,
                name: counter,
                type_ann: Some(kw::number()),
                init,
                is_var: false,
            }
        })
        .chain(flags)
        .chain(std::iter::once(raise))
        .collect();
    stmts.splice(0..0, heads);
    ast.stmts = stmts;
}

/// The bindings with a dead zone: each written one by name with its
/// write and initializer, sorted, and the unrun ones, sorted. Checks
/// every deferred binding is one or the other, or a typed `var`.
fn dead_zone_bindings(
    ast: &Ast,
    scalars: &HashMap<String, scalar::Kind>,
) -> (Vec<(String, ExprId, ExprId)>, Vec<String>) {
    let mut writes: Vec<(String, ExprId, ExprId)> = ast
        .init_writes
        .iter()
        .map(|w| match ast.get_expr(*w) {
            Expr::Assign { target, value } => match ast.get_expr(*target) {
                Expr::Ident(n) => (n.clone(), *w, *value),
                _ => unreachable!("dyn_init_tdz: an initializing write targets an Ident"),
            },
            _ => unreachable!("dyn_init_tdz: an initializing write is an Assign"),
        })
        .collect();
    writes.sort();
    for (name, _, init) in &writes {
        assert_eq!(
            ast.deferred_inits.get(name),
            Some(init),
            "dyn_init_tdz: `{name}` lost its initializing write"
        );
        assert!(
            !ast.unrun_inits.contains(name),
            "dyn_init_tdz: `{name}` both runs and not"
        );
    }
    // the measure: every binding initialized at its import has its write,
    // or holds it in a body that never runs
    assert_eq!(
        writes.len() + ast.unrun_inits.len(),
        ast.deferred_inits.len(),
        "dyn_init_tdz: every deferred binding has an initializing write"
    );
    // a typed `var` has no dead zone (§16.2.1.6.4 binds it at instantiation)
    writes.retain(|w| !ast.deferred_var(&w.0) || scalars.contains_key(&w.0));
    let mut unrun: Vec<String> = (ast.unrun_inits.iter())
        .filter(|n| !ast.deferred_var(n) || scalars.contains_key(*n))
        .cloned()
        .collect();
    unrun.sort();
    (writes, unrun)
}

/// Puts each write's flag set right after it.
pub(crate) fn set_after(s: &mut Stmt, sets: &mut HashMap<ExprId, Stmt>) {
    if let Stmt::Expr(e) = s
        && let Some(set) = sets.remove(e)
    {
        wrap(s, |w| vec![w, set]);
        return;
    }
    for c in stmt_children(s) {
        if sets.is_empty() {
            return;
        }
        set_after(c, sets);
    }
}

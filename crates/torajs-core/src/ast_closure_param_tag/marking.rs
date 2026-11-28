//! The two halves of [`super::tag_closure_arg_params`] ahead of the
//! retag: the declarations it reads, gathered once, and the marking
//! fixpoint over them.

use super::decl_table::{DeclId, Scopes, Site};
use super::defaults::mark_closure_defaults;
use super::fn_repr::why::Prov;
use super::join_arms::JoinArms;
use super::nested_ret::NestedRets;
use super::{is_closure_shaped, mark_closure_lets, mark_closure_returns};
use crate::ast::{Ast, Expr, ExprId, Param, Stmt};
use crate::ast_closure_param_tag_collect::{self as collect, ClosureAliases};
use crate::ast_closure_param_tag_member::CallSites;
use std::collections::{HashMap, HashSet};

/// The program's declarations the marking reads.
pub(super) struct Decls {
    /// fn name → [(param idx, param name)] of fn-typed params
    pub(super) fn_params: HashMap<String, Vec<(usize, String)>>,
    /// signatures of plain (non-closure-shaped, non-forwarder) decls
    /// for forwarder synthesis
    pub(super) fn_sigs: HashMap<String, (Vec<Param>, Option<String>, crate::lexer::Span)>,
    pub(super) existing_forwarders: HashSet<String>,
    /// fns with an `__fn(`-annotated return type or none: their
    /// return-site ExprIds (the unannotated ones read by
    /// `is_closure_valued`)
    pub(super) fn_returns: HashMap<String, Vec<ExprId>>,
    pub(super) unannotated: HashSet<String>,
    pub(super) closure_aliases: ClosureAliases,
}

impl Decls {
    pub(super) fn collect(ast: &Ast) -> Self {
        let mut fn_params = HashMap::new();
        let mut fn_sigs = HashMap::new();
        let mut existing_forwarders = HashSet::new();
        collect::collect_fn_decls(
            &ast.stmts,
            &mut fn_params,
            &mut fn_sigs,
            &mut existing_forwarders,
        );
        let mut fn_returns = HashMap::new();
        let mut unannotated = HashSet::new();
        collect::collect_fn_returns(&ast.stmts, &mut fn_returns, &mut unannotated);
        // `const t = <arrow>` is called as `t(...)`: mirror the lifted
        // decl's fn-typed params / returns under the ident so the
        // by-callee-name rounds see those calls (see the collect
        // sibling's `closure_let_aliases`)
        let closure_aliases = collect::closure_let_aliases(ast);
        collect::mirror_closure_aliases(
            &closure_aliases,
            &mut fn_params,
            &mut fn_returns,
            &mut unannotated,
        );
        Decls {
            fn_params,
            fn_sigs,
            existing_forwarders,
            fn_returns,
            unannotated,
            closure_aliases,
        }
    }
}

/// The marking state, and the program-wide snapshots its rounds read.
pub(super) struct Marks {
    pub(super) marked: HashSet<(String, usize)>,
    pub(super) ret_marked: HashSet<String>,
    /// (fn name, param name) of the fn-typed params a spread call
    /// reaches: their calls ride the boxed entry, as for an `any`
    /// argument passed to them directly
    pub(super) spread_boxed: HashSet<(String, String)>,
    /// the declarations holding a closure cell
    pub(super) cells: HashSet<DeclId>,
    pub(super) alias_wraps: HashSet<DeclId>,
    pub(super) fn_alias_lets: HashMap<DeclId, (ExprId, String)>,
    /// which declaration each read names
    pub(super) scopes: Scopes,
    pub(super) prov: Prov,
    sites: CallSites,
}

impl Marks {
    /// Program-wide binding snapshots (see the collect sibling's
    /// per-fn docs): closure-holding lets, and named-fn alias lets
    /// whose init wraps once a marked param receives them; then the
    /// seed marks.
    pub(super) fn seed(ast: &Ast, d: &Decls) -> Self {
        let scopes = super::slot_bind::resolve(ast);
        let mut cells = collect::closure_holding_lets(ast, &scopes);
        let mut prov = Prov::default();
        prov.names("closure-lets", &held_names(ast, &scopes, &cells));
        let relayed = crate::ast::escaping_fn_aliases(ast, &|g| d.fn_sigs.contains_key(g));
        let relayed = relayed.into_iter().map(|(init, _, _)| Site::Let(init));
        cells.extend(relayed.filter_map(|s| scopes.at(&s)));
        prov.names("relayed", &held_names(ast, &scopes, &cells));
        let fn_alias_lets = collect::fn_alias_lets(ast, &d.fn_sigs, &scopes);
        // the usage-axis seeds (see the collect sibling's doc), and the
        // calls the rounds read with the function each sits in
        let sites = CallSites::collect(ast, &d.fn_params, &d.closure_aliases);
        let mut marked = collect::usage_seed_marks(ast, &d.fn_params, &d.closure_aliases);
        prov.marks("usage", &marked);
        marked.extend(sites.escaped_marks(&d.fn_params));
        prov.marks("escaped", &marked);
        marked.extend(crate::ast_closure_param_tag_axes::nested_fn_arg_seeds(
            ast,
            &d.fn_params,
        ));
        prov.marks("nested", &marked);
        // code compiled apart from a unit module may hand its entries a closure
        let entries = d.fn_params.iter().filter(|(f, _)| ast.units.is_entry(f));
        marked.extend(entries.flat_map(|(f, ps)| ps.iter().map(|(i, _)| (f.clone(), *i))));
        prov.marks("entry", &marked);
        Marks {
            marked,
            ret_marked: HashSet::new(),
            spread_boxed: HashSet::new(),
            cells,
            alias_wraps: HashSet::new(),
            fn_alias_lets,
            scopes,
            prov,
            sites,
        }
    }

    /// Mark fn-typed params that receive a closure-shaped argument and
    /// `__fn(`-annotated returns that yield one. Fixpoint: a marked
    /// param itself becomes closure-holding (it may be forwarded
    /// verbatim into another fn's fn-typed param or returned), and a
    /// ret-marked fn's call results are closure-shaped in turn.
    pub(super) fn fixpoint(&mut self, ast: &Ast, d: &Decls, nested_rets: &NestedRets) {
        let joins = JoinArms::collect(ast, &d.fn_params);
        loop {
            let mut changed = self.arg_round(ast, d);
            let params: Vec<DeclId> = (self.marked.iter())
                .flat_map(|(f, i)| param_decls(&self.scopes, d, f, *i))
                .collect();
            for p in params {
                changed |= self.cells.insert(p);
            }
            self.note(ast, "param-name");
            changed |= mark_closure_returns(
                ast,
                &d.fn_returns,
                &d.unannotated,
                (&self.cells, &self.scopes),
                &mut self.ret_marked,
            );
            self.note(ast, "ret");
            let lets = (&mut self.cells, &self.scopes);
            changed |= mark_closure_lets(ast, &self.ret_marked, lets);
            self.note(ast, "lets");
            changed |= nested_rets.round(&mut self.ret_marked);
            self.note(ast, "nested-ret");
            // member calls, and the backward round: what reaches a marked
            // slot from the calling frame carries the closure shape too
            // (see the member sibling), as does a parameter a choice joins
            // with a cell (see the join_arms sibling)
            let (held, rets) = ((&self.cells, &self.scopes), &self.ret_marked);
            let shaped = |e| is_closure_shaped(ast, e, held, rets);
            let (ms, rs) =
                (self.sites).round(ast, &d.fn_params, &d.fn_returns, &self.marked, &shaped);
            let js = joins.marks(&shaped);
            for m in ms.into_iter().chain(js) {
                changed |= self.marked.insert(m);
            }
            for r in rs {
                changed |= self.ret_marked.insert(r);
            }
            self.note(ast, "member-join");
            let held = (&self.cells, &self.scopes);
            if mark_closure_defaults(ast, &d.fn_params, held, &self.ret_marked, &mut self.marked) {
                changed = true;
            }
            self.note(ast, "default");
            if !changed {
                break;
            }
        }
    }

    /// The by-callee-name round over direct calls. True when it marked
    /// a param or elected an alias let for the wrap.
    fn arg_round(&mut self, ast: &Ast, d: &Decls) -> bool {
        let mut changed = false;
        for e in &ast.exprs {
            let Expr::Call { callee, args } = e else {
                continue;
            };
            let Expr::Ident(fname) = ast.get_expr(*callee) else {
                continue;
            };
            let Some(fps) = d.fn_params.get(fname) else {
                continue;
            };
            let spread = spread_fed(ast, args);
            for (idx, pname) in fps {
                if spread {
                    changed |= self.marked.insert((fname.clone(), *idx));
                    (self.spread_boxed).insert((fname.clone(), pname.clone()));
                    continue;
                }
                let Some(arg) = args.get(*idx) else {
                    continue;
                };
                let held = (&self.cells, &self.scopes);
                if is_closure_shaped(ast, *arg, held, &self.ret_marked)
                    && self.marked.insert((fname.clone(), *idx))
                {
                    changed = true;
                }
                // named-fn alias into an already-marked slot — see
                // `fn_alias_lets`
                if !self.marked.contains(&(fname.clone(), *idx))
                    || !matches!(ast.get_expr(*arg), Expr::Ident(_))
                {
                    continue;
                }
                let aliases: Vec<DeclId> = (self.scopes.decls_of(*arg))
                    .filter(|a| self.fn_alias_lets.contains_key(a))
                    .collect();
                for a in aliases {
                    if self.alias_wraps.insert(a) {
                        self.cells.insert(a);
                        changed = true;
                    }
                }
            }
        }
        self.note(ast, "arg-shaped");
        changed
    }

    pub(super) fn note(&mut self, ast: &Ast, stage: &str) {
        let held = held_names(ast, &self.scopes, &self.cells);
        (self.prov).note(stage, &self.marked, &self.ret_marked, &held);
    }
}

/// The parameter declarations a mark on `(f, i)` lands on: `f`'s own,
/// and an arrow-bound name's lifted declarations (see the collect
/// sibling's `closure_let_aliases`).
fn param_decls(scopes: &Scopes, d: &Decls, f: &str, i: usize) -> Vec<DeclId> {
    let own = scopes.at(&Site::Param(f.to_string(), i));
    let lifted = d.closure_aliases.get(f).into_iter().flatten();
    let lifted = lifted.filter_map(|(l, shift)| scopes.at(&Site::Param(l.clone(), i + shift)));
    own.into_iter().chain(lifted).collect()
}

/// The call spreads an argument (§13.3.8.1): its whole argument list
/// is materialized as `any` elements, the positions written before the
/// spread too, so a fn-typed slot may take a function of any signature.
fn spread_fed(ast: &Ast, args: &[ExprId]) -> bool {
    (args.iter()).any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }))
}

/// The names of the closure-holding declarations, for the provenance
/// lines; built only while they are printed.
fn held_names(ast: &Ast, scopes: &Scopes, cells: &HashSet<DeclId>) -> HashSet<String> {
    if !super::fn_repr::on() {
        return HashSet::new();
    }
    let mut names: HashMap<DeclId, String> = HashMap::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        match s {
            Stmt::LetDecl { name, init, .. } => {
                names.extend(scopes.at(&Site::Let(*init)).map(|d| (d, name.clone())));
            }
            Stmt::FnDecl { name, params, .. } => {
                for (i, p) in params.iter().enumerate() {
                    let site = Site::Param(name.clone(), i);
                    names.extend(scopes.at(&site).map(|d| (d, p.name.clone())));
                }
            }
            _ => {}
        }
        super::push_child_stmts(s, &mut stack);
    }
    cells.iter().filter_map(|d| names.get(d).cloned()).collect()
}

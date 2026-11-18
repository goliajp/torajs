//! The two halves of [`super::tag_closure_arg_params`] ahead of the
//! retag: the declarations it reads, gathered once, and the marking
//! fixpoint over them.

use super::defaults::mark_closure_defaults;
use super::fn_repr::why::Prov;
use super::join_arms::JoinArms;
use super::nested_ret::NestedRets;
use super::{is_closure_shaped, mark_closure_lets, mark_closure_returns};
use crate::ast::{Ast, Expr, ExprId, Param};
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
    pub(super) closure_idents: HashSet<String>,
    pub(super) alias_wraps: HashSet<String>,
    pub(super) fn_alias_lets: HashMap<String, (ExprId, String)>,
    pub(super) bound: HashSet<ExprId>,
    pub(super) prov: Prov,
    sites: CallSites,
}

impl Marks {
    /// Program-wide binding snapshots (see the collect sibling's
    /// per-fn docs): closure-holding lets, and named-fn alias lets
    /// whose init wraps once a marked param receives them; then the
    /// seed marks.
    pub(super) fn seed(ast: &Ast, d: &Decls) -> Self {
        let mut closure_idents = collect::closure_holding_lets(ast);
        let mut prov = Prov::default();
        prov.names("closure-lets", &closure_idents);
        let relayed = crate::ast::escaping_fn_aliases(ast, &|g| d.fn_sigs.contains_key(g));
        closure_idents.extend(relayed.into_iter().map(|(_, local, _)| local));
        prov.names("relayed", &closure_idents);
        let fn_alias_lets = collect::fn_alias_lets(ast, &d.fn_sigs);
        let bound = super::slot_bind::slot_bound_reads(ast);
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
            closure_idents,
            alias_wraps: HashSet::new(),
            fn_alias_lets,
            bound,
            prov,
            sites,
        }
    }

    /// Mark fn-typed params that receive a closure-shaped argument and
    /// `__fn(`-annotated returns that yield one. Fixpoint: a marked
    /// param's name itself becomes closure-holding (it may be forwarded
    /// verbatim into another fn's fn-typed param or returned), and a
    /// ret-marked fn's call results are closure-shaped in turn.
    pub(super) fn fixpoint(&mut self, ast: &Ast, d: &Decls, nested_rets: &NestedRets) {
        let joins = JoinArms::collect(ast, &d.fn_params);
        loop {
            let mut changed = self.arg_round(ast, d);
            for (fname, idx) in &self.marked {
                if let Some(fps) = d.fn_params.get(fname)
                    && let Some((_, pname)) = fps.iter().find(|(i, _)| i == idx)
                    && self.closure_idents.insert(pname.clone())
                {
                    changed = true;
                }
            }
            self.note("param-name");
            changed |= mark_closure_returns(
                ast,
                &d.fn_returns,
                &d.unannotated,
                (&self.closure_idents, &self.bound),
                &mut self.ret_marked,
            );
            self.note("ret");
            changed |= mark_closure_lets(ast, &self.ret_marked, &mut self.closure_idents);
            self.note("lets");
            changed |= nested_rets.round(&mut self.ret_marked);
            self.note("nested-ret");
            // member calls, and the backward round: what reaches a marked
            // slot from the calling frame carries the closure shape too
            // (see the member sibling), as does a parameter a choice joins
            // with a cell (see the join_arms sibling)
            let (held, bound, rets) = (&self.closure_idents, &self.bound, &self.ret_marked);
            let shaped = |e| is_closure_shaped(ast, e, held, bound, rets);
            let (ms, rs) =
                (self.sites).round(ast, &d.fn_params, &d.fn_returns, &self.marked, &shaped);
            let js = joins.marks(&shaped);
            for m in ms.into_iter().chain(js) {
                changed |= self.marked.insert(m);
            }
            for r in rs {
                changed |= self.ret_marked.insert(r);
            }
            self.note("member-join");
            let held = (&self.closure_idents, &self.bound);
            if mark_closure_defaults(ast, &d.fn_params, held, &self.ret_marked, &mut self.marked) {
                changed = true;
            }
            self.note("default");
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
            for (idx, _) in fps {
                let Some(arg) = args.get(*idx) else {
                    continue;
                };
                let (held, bound, rets) = (&self.closure_idents, &self.bound, &self.ret_marked);
                if is_closure_shaped(ast, *arg, held, bound, rets)
                    && self.marked.insert((fname.clone(), *idx))
                {
                    changed = true;
                }
                // named-fn alias into an already-marked slot — see
                // `fn_alias_lets`
                if self.marked.contains(&(fname.clone(), *idx))
                    && let Expr::Ident(x) = ast.get_expr(*arg)
                    && self.fn_alias_lets.contains_key(x)
                    && self.alias_wraps.insert(x.clone())
                {
                    self.closure_idents.insert(x.clone());
                    changed = true;
                }
            }
        }
        self.note("arg-shaped");
        changed
    }

    pub(super) fn note(&mut self, stage: &str) {
        (self.prov).note(stage, &self.marked, &self.ret_marked, &self.closure_idents);
    }
}

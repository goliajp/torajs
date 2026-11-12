//! Which dynamic-import candidates the dispatcher must answer with a
//! SyntaxError reject instead of their namespace: the speculative parse
//! of each candidate file, and the link's poison verdict. Split from
//! `dyn_import_dispatcher.rs` and `dyn_import.rs` to keep those files
//! under the size line.

use crate::ast::{Ast, Expr, Stmt};
use crate::{lexer, parser};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::decl_name;
use super::dyn_import::DynTarget;
use super::graph::ModuleGraph;
use super::resolve_helpers::NsAccum;

/// 426-01 — candidates whose namespace depends on a re-export binding
/// that never materialized. A circular indirect-export chain
/// (`export { x } from` A→B→A) deduplicates to nothing in the BFS:
/// the synthetic `__reex_<ns>_<face>` binding is requested but no
/// declaration ever injects. Per §16.2.1.5 the module fails to
/// instantiate with a SyntaxError — and a dyn-import candidate must
/// reject its promise, never fail the build. A missing (non-circular)
/// indirect export takes the same verdict: same ResolveExport step,
/// same SyntaxError. The dispatcher emits a SyntaxError throw for
/// these entries (riding its own reject-on-abrupt catch) and never
/// references the namespace, so the dangling binding keeps no use
/// site and the checker stays quiet.
/// A candidate is also poisoned when any of its namespace bindings is
/// AMBIGUOUS — two `export * from` clauses landed the same requested
/// spelling from different modules (§16.2.1.6.3 "ambiguous", the
/// t262 instn-iee-err-ambiguous-import family): same ResolveExport
/// verdict, same SyntaxError reject.
fn poisoned_candidates(
    table: &[(String, DynTarget)],
    ns_accums: &HashMap<String, NsAccum>,
    injections: &[Stmt],
    ambiguous_locals: &HashSet<String>,
) -> HashSet<String> {
    let namespaces = table.iter().filter_map(|(_, t)| match t {
        DynTarget::Namespace { ns, .. } | DynTarget::Synthetic { ns, .. } => Some(ns),
        DynTarget::SyntaxError(_) => None,
    });
    let needs_scan = namespaces
        .clone()
        .any(|ns| ns_accums.get(ns).is_some_and(reex_backed));
    let mut declared: HashSet<String> = HashSet::new();
    if needs_scan {
        collect_decl_names(injections, &mut declared);
    }
    namespaces
        .filter(|ns| {
            ns_accums.get(ns.as_str()).is_some_and(|acc| {
                acc.fields().iter().any(|(_, local)| {
                    ambiguous_locals.contains(local)
                        || (local.starts_with("__reex_") && !declared.contains(local))
                })
            })
        })
        .cloned()
        .collect()
}

/// The modules whose own link fails, and every candidate whose graph
/// reaches one of them.
#[derive(Default)]
pub(super) struct Poisoned {
    aliases: HashSet<String>,
    /// Every module whose link fails: its graph reaches a module whose
    /// own link does.
    failing: HashSet<PathBuf>,
}

impl Poisoned {
    /// `failing` holds the modules with an ImportEntry or an indirect
    /// export that does not resolve (`static_resolution::finalize`);
    /// a candidate whose namespace names an unresolved or ambiguous
    /// binding ([`poisoned_candidates`]) fails its own module's link.
    /// §16.2.1.6.4 links a module's whole graph, deferred requests
    /// included, so a module fails whenever its graph reaches one of
    /// those, whether or not an `import()` names it.
    // the dispatcher's tables, each owned by a different stage
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        table: &[(String, DynTarget)],
        ns_accums: &HashMap<String, NsAccum>,
        injections: &[Stmt],
        ambiguous_locals: &HashSet<String>,
        mut failing: HashSet<PathBuf>,
        graph: &ModuleGraph,
        dyn_roots: &[(PathBuf, String)],
    ) -> Self {
        let own = poisoned_candidates(table, ns_accums, injections, ambiguous_locals);
        failing.extend(
            dyn_roots
                .iter()
                .filter(|(_, alias)| own.contains(alias))
                .map(|(path, _)| path.clone()),
        );
        let failing = reaching(graph, failing);
        let aliases = dyn_roots
            .iter()
            .filter(|(root, _)| failing.contains(root))
            .map(|(_, alias)| alias.clone())
            .collect();
        Poisoned { aliases, failing }
    }

    /// Whether the dispatcher mints a candidate's evaluation function
    /// and the state object that memoizes it (`__dyn_eval_<k>`,
    /// `__dyn_memo_<k>`): every candidate whose link does not fail. A
    /// poisoned one answers the SyntaxError reject and has neither, so
    /// no other synthesized statement may name them.
    pub(super) fn mints_eval(&self, alias: &str) -> bool {
        !self.aliases.contains(alias)
    }

    /// Whether linking `path` fails: its graph reaches a module whose
    /// own link fails.
    pub(super) fn link_fails(&self, path: &Path) -> bool {
        self.failing.contains(path)
    }

    /// The modules waiting for an `import()` that run: a module whose
    /// link fails never evaluates, nor does a candidate that mints no
    /// evaluation function. Their bodies are dropped, and with them the
    /// initializing writes they hold (`unrun`).
    pub(super) fn running_modules<'a>(
        &self,
        ast: &mut Ast,
        modules: impl Iterator<Item = &'a (PathBuf, Vec<Stmt>)>,
        candidates: &HashMap<String, Vec<Stmt>>,
    ) -> Vec<&'a (PathBuf, Vec<Stmt>)> {
        for (_, body) in candidates.iter().filter(|(a, _)| !self.mints_eval(a)) {
            unrun(ast, body);
        }
        let (fail, run): (Vec<_>, Vec<_>) = modules.partition(|(p, _)| self.link_fails(p));
        for (_, body) in fail {
            unrun(ast, body);
        }
        run
    }
}

/// Moves the initializing writes among the statements of a body that
/// never runs from `Ast::init_writes` to `Ast::unrun_inits`: each
/// binding stays in its dead zone, and its reads, all in the graph whose
/// link fails, are dead code.
pub(in crate::modules) fn unrun(ast: &mut Ast, body: &[Stmt]) {
    for s in body {
        let Stmt::Expr(w) = s else { continue };
        if !ast.init_writes.remove(w) {
            continue;
        }
        let Expr::Assign { target, .. } = ast.get_expr(*w) else {
            unreachable!("an initializing write is an Assign")
        };
        let target = *target;
        ast.init_write_targets.remove(&target);
        let Expr::Ident(name) = ast.get_expr(target) else {
            unreachable!("an initializing write targets an Ident")
        };
        let name = name.clone();
        ast.unrun_inits.insert(name);
    }
}

/// Every module whose requests, deferred ones included, reach one of
/// `failing` (those included). Every module that requests anything is
/// in the evaluation order.
fn reaching(graph: &ModuleGraph, mut failing: HashSet<PathBuf>) -> HashSet<PathBuf> {
    let modules = if failing.is_empty() {
        Vec::new()
    } else {
        graph.evaluation_order()
    };
    loop {
        let more: Vec<&PathBuf> = modules
            .iter()
            .filter(|p| !failing.contains(*p))
            .filter(|p| graph.requests(p).iter().any(|r| failing.contains(r)))
            .collect();
        if more.is_empty() {
            return failing;
        }
        failing.extend(more.into_iter().cloned());
    }
}

fn reex_backed(acc: &NsAccum) -> bool {
    acc.fields()
        .iter()
        .any(|(_, local)| local.starts_with("__reex_"))
}

pub(super) fn collect_decl_names(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::Multi(inner) => collect_decl_names(inner, out),
            _ => {
                if let Some(n) = decl_name(s) {
                    out.insert(n);
                }
            }
        }
    }
}

/// Parse the candidate into a throwaway arena. `None` = unreadable —
/// not a candidate; `Some(Err(reason))` = readable but not module code
/// tr compiles (the same three judgements `load_lib_section` makes of
/// a requested module, minus the link). A built-in module's source is
/// read as the walk reads it.
pub(super) fn speculative_probe(path: &Path) -> Option<Result<Ast, String>> {
    let (src, _) = super::load_builtin::module_text(path).ok()?;
    let dialect = parser::Dialect::of_path(path);
    let tokens = match lexer::tokenize_as(&src, false, dialect) {
        Ok(t) => t,
        Err(e) => return Some(Err(format!("lex: {e}"))),
    };
    let mut probe = Ast::default();
    if let Err(e) = parser::parse_into_as(&src, &tokens, &mut probe, dialect) {
        return Some(Err(format!("parse: {e}")));
    }
    if let Some(msg) = crate::ast::early_label_errors_in(&probe.stmts, &probe.exprs) {
        return Some(Err(msg));
    }
    if let Some(msg) = crate::ast_early_redecl::module_top_level_redecl(&probe.stmts) {
        return Some(Err(msg));
    }
    let stmts = std::mem::take(&mut probe.stmts);
    probe.stmts = super::split_decls::split_declarations(&probe, stmts);
    Some(Ok(probe))
}

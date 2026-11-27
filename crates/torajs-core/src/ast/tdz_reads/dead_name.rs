//! A dead-zone read names a binding that exists but is not initialized
//! yet (§14.2.2 creates every `let` / `const` of a list when the list is
//! entered, so from its first statement the list's own binding shadows
//! any outer one). The mark makes the lowering raise at the read; it
//! does not stop a lane that resolves the read by its SPELLING from
//! reaching some other binding of the same name first: a direct call
//! looks the name up in the function table, the checker finds the outer
//! declaration and types the read (and rejects a legal program when the
//! outer signature does not fit), an initializer aliases the outer
//! function.
//!
//! So every marked read is given a spelling no binding has. It then
//! takes the path an unbound dead-zone read takes: the checker answers
//! any, a call goes through the any lane, which evaluates the callee
//! (and raises) before any argument (§13.3.6.1), and every other read
//! raises and yields a placeholder. The raise names the source spelling
//! through `renamed_binding_display`.
//!
//! Write targets keep their name: an assignment or update target is
//! lowered by finding its storage, which needs the binding.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, Expr, ExprId, Stmt};

/// Respell the marked reads in `marks`; each source name gets one fresh
/// spelling shared by all of its reads.
pub(super) fn respell_dead_reads(ast: &mut Ast, marks: &HashSet<ExprId>) {
    if marks.is_empty() {
        return;
    }
    let mut targets: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        if let Expr::Assign { target, .. } | Expr::PostIncr { target, .. } = e {
            targets.insert(*target);
        }
    }
    let mut reads: Vec<ExprId> = marks.difference(&targets).copied().collect();
    if reads.is_empty() {
        return;
    }
    reads.sort_unstable_by_key(|e| e.0);
    let mut taken = spelled_names(ast);
    let mut fresh_of: HashMap<String, String> = HashMap::new();
    for eid in reads {
        let Expr::Ident(name) = &ast.exprs[eid.0 as usize] else {
            unreachable!("tdz reads: a mark names an identifier read")
        };
        let fresh = match fresh_of.get(name) {
            Some(f) => f.clone(),
            None => {
                let name = name.clone();
                let fresh = mint(ast, &name, &mut taken);
                fresh_of.insert(name, fresh.clone());
                fresh
            }
        };
        ast.exprs[eid.0 as usize] = Expr::Ident(fresh);
    }
}

fn mint(ast: &mut Ast, name: &str, taken: &mut HashSet<String>) -> String {
    let fresh = (0usize..)
        .map(|k| format!("{name}_tdz{k}"))
        .find(|c| !taken.contains(c))
        .expect("an unused spelling exists");
    taken.insert(fresh.clone());
    let shown =
        (ast.renamed_binding_display.get(name)).map_or_else(|| name.to_string(), Clone::clone);
    ast.renamed_binding_display.insert(fresh.clone(), shown);
    // the respelling stands for a program binding, so it must not read
    // as a name the compiler minted (those stay hard errors when unbound)
    if crate::ast::is_synthesized_dunder(ast, &fresh) {
        ast.source_dunder_idents.insert(fresh.clone());
    }
    fresh
}

/// Every name the program reads or binds anywhere, nested bodies included.
fn spelled_names(ast: &Ast) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Ident(n) | Expr::New { class_name: n, .. } => {
                out.insert(n.clone());
            }
            Expr::ArrowFn { params, body, .. } => {
                out.extend(params.iter().map(|p| p.name.clone()));
                for s in body {
                    stmt_binders(s, &mut out);
                }
            }
            _ => {}
        }
    }
    for s in &ast.stmts {
        stmt_binders(s, &mut out);
    }
    out
}

fn stmt_binders(s: &Stmt, out: &mut HashSet<String>) {
    match s {
        Stmt::FnDecl {
            name, params, body, ..
        } => {
            out.insert(name.clone());
            out.extend(params.iter().map(|p| p.name.clone()));
            for b in body {
                stmt_binders(b, out);
            }
            return;
        }
        Stmt::LetDecl { name, .. }
        | Stmt::UsingDecl { name, .. }
        | Stmt::ClassDecl { name, .. }
        | Stmt::TypeDecl { name, .. } => {
            out.insert(name.clone());
        }
        Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => {
            out.insert(var_name.clone());
        }
        Stmt::Try {
            catch_param: Some(p),
            ..
        } => {
            out.insert(p.clone());
        }
        _ => {}
    }
    for c in super::super::desugar_with::walk::stmt_children_ref(s) {
        stmt_binders(c, out);
    }
}

#[cfg(test)]
mod tests;

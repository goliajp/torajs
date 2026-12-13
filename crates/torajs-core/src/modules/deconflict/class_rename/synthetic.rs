use std::collections::HashSet;

use crate::ast::{Ast, Expr, Stmt};

use super::{priv_prefix, swap_prefix};

/// Top-level parser synthetics that bake the class name into their
/// OWN decl name: `__ccmk_<C>_<n>` computed-key hoists and
/// `__cm_gen_<C>__<m>` generator forwarder fns. The census skips
/// them as census candidates (they follow their class, here).
pub(super) fn rename_synth_decls(
    lib_section: &mut [Stmt],
    old: &str,
    new: &str,
    hidden: &HashSet<String>,
    hidden_inject: &mut HashSet<String>,
) {
    let pairs = [
        (format!("__ccmk_{old}_"), format!("__ccmk_{new}_")),
        (format!("__cm_gen_{old}__"), format!("__cm_gen_{new}__")),
    ];
    for s in lib_section.iter_mut() {
        let inner = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_mut(),
            other => other,
        };
        if let Stmt::FnDecl { name, .. } | Stmt::LetDecl { name, .. } = inner {
            for (pre, pre_n) in &pairs {
                if let Some(nn) = swap_prefix(name, pre, pre_n) {
                    // The fn-table rows keyed on the derived spelling
                    // were copied by `migrate_name_keyed_tables`. The
                    // hidden-injection entry follows the new spelling
                    // whichever side of the class the census reached
                    // first (the skip arm inserts the OLD name when
                    // it runs before this rename, and can no longer
                    // match afterwards).
                    if hidden_inject.remove(name) || hidden.contains(name.as_str()) {
                        hidden_inject.insert(nn.clone());
                    }
                    *name = nn;
                    break;
                }
            }
        }
    }
}

/// Arena-side baked spellings in the lib slice: `New.class_name`
/// stays with the shared census rewrite (the mangles map); this walk
/// owns the PREFIX bakes — `__ccmk_` / `__cm_gen_` / `__cm_` /
/// `__sm_` idents (computed-key reads, forwarder callees, generator
/// super-call resolutions naming the parent), `__priv_<C>__` member
/// reference spellings, and the `#x in o` / field-add marker key
/// strings (recognized structurally through their `__torajs_priv_in_op`
/// / `__torajs_priv_field_add` calls so an
/// ordinary user string is never touched).
pub(super) fn rewrite_arena_bakes(ast: &mut Ast, lib_expr_offset: usize, old: &str, new: &str) {
    let in_op_keys: Vec<usize> = ast.exprs[lib_expr_offset..]
        .iter()
        .filter_map(|e| {
            let Expr::Call { callee, args } = e else {
                return None;
            };
            let Expr::Ident(cn) = &ast.exprs[callee.0 as usize] else {
                return None;
            };
            if cn != "__torajs_priv_in_op" && cn != crate::ast::private_brand::FIELD_ADD {
                return None;
            }
            args.first().map(|a| a.0 as usize)
        })
        .collect();
    let ident_pairs = [
        (format!("__ccmk_{old}_"), format!("__ccmk_{new}_")),
        (format!("__cm_gen_{old}__"), format!("__cm_gen_{new}__")),
        (format!("__cm_{old}__"), format!("__cm_{new}__")),
        (format!("__sm_{old}__"), format!("__sm_{new}__")),
    ];
    let (pre_old, pre_new) = (priv_prefix(old), priv_prefix(new));
    for e in ast.exprs[lib_expr_offset..].iter_mut() {
        match e {
            Expr::Ident(n) => {
                for (pre, pre_n) in &ident_pairs {
                    if let Some(nn) = swap_prefix(n, pre, pre_n) {
                        *n = nn;
                        break;
                    }
                }
            }
            Expr::Member { name, .. } | Expr::OptChain { name, .. } => {
                if let Some(nn) = swap_prefix(name, &pre_old, &pre_new) {
                    *name = nn;
                }
            }
            _ => {}
        }
    }
    for i in in_op_keys {
        if let Expr::String(s) = &mut ast.exprs[i]
            && let Some(st) = s.as_str()
            && let Some(nn) = swap_prefix(st, &pre_old, &pre_new)
        {
            *s = nn.into();
        }
    }
}

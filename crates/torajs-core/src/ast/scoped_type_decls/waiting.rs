//! Nested type declarations that wait for the binding-tracking walk.

use std::collections::HashSet;

use super::Env;
use super::type_query;
use crate::ast::Stmt;
use crate::ast::scalar_alias_spell::type_words;

/// The declarations of one scope that wait for the binding-tracking
/// walk: those holding a type query, and those naming one that waits,
/// here or further out (a chain `type A = typeof x; type B = A` moves
/// as a whole, or `B` would be lifted naming an `A` no longer in scope).
pub(super) fn waiting_decls(lists: &[&mut Vec<Stmt>], env: &Env) -> HashSet<String> {
    let mut waiting = HashSet::new();
    if env.values.is_tracking() {
        return waiting;
    }
    let decls: Vec<_> = lists
        .iter()
        .flat_map(|l| l.iter())
        .filter_map(|s| match s {
            Stmt::TypeDecl {
                name,
                type_params,
                fields,
                ..
            } => Some((name, type_params, fields)),
            _ => None,
        })
        .collect();
    let own: HashSet<&str> = decls.iter().map(|d| d.0.as_str()).collect();
    let waits_on = |w: &str, tps: &[String], waiting: &HashSet<String>| {
        !tps.iter().any(|t| t == w)
            && (waiting.contains(w) || (!own.contains(w) && env.waiting.contains(w)))
    };
    loop {
        let before = waiting.len();
        for (name, tps, fields) in &decls {
            if !waiting.contains(*name)
                && (type_query::in_fields(fields)
                    || fields
                        .iter()
                        .any(|(_, t)| type_words(t).any(|w| waits_on(w, tps, &waiting))))
            {
                waiting.insert((*name).clone());
            }
        }
        if waiting.len() == before {
            return waiting;
        }
    }
}

//! The vtable-slot row of the this-first tiers: an overridden method
//! whose rows read `arguments`.
//!
//! Every row of a vtable slot is entered through one signature (the
//! slot ABI check refuses a slot whose rows disagree), so the count
//! cannot ride one row alone: either the whole slot carries the hidden
//! argc right after `__this`, or none of it does, and the same holds
//! for the argv pointer behind it. A slot takes the argc when some row
//! reads `arguments`, and the argv pointer too when some row reads
//! argument values; the rows that read less carry slots they ignore.
//! The `__dispatch_` stub shares the slot's signature, so it carries
//! the slot too, and forwards its own count and buffer to the row it
//! calls.
//!
//! A name several unrelated classes declare without any override has
//! no slot, so each of its rows takes the tier its own body reads: the
//! sibling lane inserts the slots of the one body it resolves a call
//! to, and a crossing whose bodies' signatures differ, hidden slots
//! included, calls by name through the any lane. A hot row that never
//! reads `arguments` keeps its declared signature beside a same-named
//! row of an unrelated class that does.
//!
//! The callers that reach a row: the vtable and sibling lanes (which
//! insert the count the source wrote), direct calls by name (`super.m`,
//! a devirtualized site; the direct-call terminal), and the boxed
//! adapter (its own argc). A row a value use, a spread site, an
//! accessor or protocol lane can reach keeps the whole slot off.

use super::super::arguments_object_walkers::{
    body_has_any_arguments_touch, body_has_arguments_length, body_has_non_length_arguments_touch,
};
use super::super::{Ast, Param, Stmt};
use super::method::accessor_or_protocol;
use super::{has_spread_call_site, name_only_called_directly};

/// The rows and `__dispatch_` stubs of every vtable slot the argc tier
/// admits (head width 1), each with whether its slot takes the argv
/// pointer too; computed once per program for both askers in the
/// parent.
pub(in super::super) fn collect_slot_tiers(
    ast: &Ast,
    excluded: &std::collections::HashSet<String>,
) -> Vec<(String, bool)> {
    let decls: std::collections::HashMap<&str, (&[Param], &[Stmt])> =
        super::super::toplevel_stmts_flat(ast)
            .into_iter()
            .filter_map(|s| match s {
                Stmt::FnDecl {
                    name, params, body, ..
                } => Some((name.as_str(), (params.as_slice(), body.as_slice()))),
                _ => None,
            })
            .collect();
    let decl_names: Vec<String> = decls.keys().map(|k| k.to_string()).collect();
    let mut out = Vec::new();
    for (m, by_root) in super::super::vtable_slot::slot_groups_by_name(ast) {
        let rows: Vec<&String> = by_root.values().flatten().collect();
        let stubs = super::super::vtable_slot::dispatch_stub_names(decl_names.iter(), &m);
        let Some((rows, values)) = admitted_rows(ast, excluded, &decls, &rows, &stubs) else {
            continue;
        };
        out.extend(rows.into_iter().chain(stubs).map(|n| (n, values)));
    }
    // a name unrelated classes declare and none overrides holds no
    // slot: each row takes the tier its own body reads, since the
    // sibling lane inserts the slots of the one body it resolves to and
    // a crossing whose bodies' signatures differ goes by name
    let mut siblings: Vec<&String> = (ast.method_owners.keys())
        .filter(|m| !ast.method_index.contains_key(*m))
        .collect();
    siblings.sort();
    for m in siblings {
        for c in &ast.method_owners[m] {
            let prefix = format!("__cm_{c}__{m}");
            let rows = decl_names.iter().filter(|k| {
                (k.strip_prefix(prefix.as_str()))
                    .is_some_and(|r| r.is_empty() || r.starts_with("$$"))
            });
            for row in rows {
                if let Some((rows, values)) = admitted_rows(ast, excluded, &decls, &[row], &[]) {
                    out.extend(rows.into_iter().map(|n| (n, values)));
                }
            }
        }
    }
    out
}

/// The slot's rows and whether some row reads argument values when
/// the slot takes the argc tier, `None` when it stays on its declared
/// signature.
fn admitted_rows(
    ast: &Ast,
    excluded: &std::collections::HashSet<String>,
    decls: &std::collections::HashMap<&str, (&[Param], &[Stmt])>,
    rows: &[&String],
    stubs: &[String],
) -> Option<(Vec<String>, bool)> {
    let (mut reads_length, mut values) = (false, false);
    for row in rows {
        let (params, body) = decls.get(row.as_str())?;
        if !row_shape_admits(params) || accessor_or_protocol(ast, row) {
            return None;
        }
        // one walk turns away the rows that never spell `arguments`
        if !body_has_any_arguments_touch(ast, body) {
            continue;
        }
        if body_has_non_length_arguments_touch(ast, body) {
            values = true;
        } else {
            reads_length |= body_has_arguments_length(ast, body);
        }
    }
    if !reads_length && !values {
        return None;
    }
    let names = rows
        .iter()
        .map(|r| r.as_str())
        .chain(stubs.iter().map(|s| s.as_str()));
    for n in names {
        if excluded.contains(n)
            || has_spread_call_site(ast, n)
            || !name_only_called_directly(ast, n)
        {
            return None;
        }
    }
    Some((rows.iter().map(|r| r.to_string()).collect(), values))
}

/// A row's declaration has the plain receiver head and no parameter a
/// call-site reshape packs (rest, destructured).
fn row_shape_admits(params: &[Param]) -> bool {
    params.first().is_some_and(|p| p.name == "__this")
        && params.get(1).is_none_or(|p| p.name != "__new_target")
        && !params
            .iter()
            .any(|p| p.is_rest || p.name.starts_with("__param_destr_"))
}

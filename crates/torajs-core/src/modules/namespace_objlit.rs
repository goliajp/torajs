//! Namespace-object materialization — the P13-S2 half of the BFS
//! resolver's helpers, carved out of `resolve_helpers` at the
//! 500-line boundary. That sibling answers "which requests still
//! need walking, and what does a lib contribute"; this one answers
//! "what does a namespace alias become".
//!
//! One mint, one shape. A static `import * as ns` and a dynamic
//! `import()` candidate's `__dyn_ns_c<k>` both bind a synthetic
//! top-level `let` that exists from the program's start. §16.2.1.10
//! GetModuleNamespace makes the object at its first request; making it
//! earlier cannot be observed, as every field is a cell over its
//! binding. A module below the candidate in an import cycle binds
//! the same object (`repeat_request::share_repeat_namespace`), and the
//! candidate's `__dyn_eval_c<k>` answers it once the body has run. Its
//! fields over bindings not yet written are cells that know their dead
//! zone (`ns_tdz_flag`). Both are `let <alias> = { … }` rows in
//! `namespace_bindings`, which is what routes them into the dynobj lane
//! and the `module_ns_finalize` call that gives the object its §10.4.6
//! attributes.

use crate::ast::PropKey;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use super::dyn_import_poison::Poisoned;
use super::graph::ModuleGraph;
use super::ns_tables::NsTables;

mod captured;

/// P13-S2 — materialize each namespace alias as a synthetic
/// `let <alias> = { name1: name1, name2: name2, ... }`. Each field's
/// value is an `Ident(name)` referencing an already-injected lib decl,
/// so member access (`<alias>.<name>`) resolves through the struct's
/// field type.
///
/// Emission waits until the BFS has drained — that is what lets a
/// star re-export contribute to a namespace whose own lib was walked
/// several work items earlier. Order is REVERSE discovery: a namespace
/// can only name another that was discovered while walking it
/// (`export * as inner from "m"`), so the later-discovered one has to
/// bind first.
///
/// Where it lands: a module may read its own namespace object in its
/// body (`import * as ns from "./self"` — `Object.keys(ns)`), where
/// §16.2.1.10 GetModuleNamespace makes it. Making it earlier cannot be
/// observed, as every field is a cell over its binding. The object a
/// module was first walked under (`alias_by_path`) therefore goes in
/// FRONT of that module's own statements, or of those of a module
/// that reaches it through its requests and runs ahead of them in an
/// import cycle (§16.2.1.6.4 binds the importer's namespace before any
/// body runs, also one reached through `export * as`); its fields over
/// bindings declared after it are cells (`ns_live_exports`) that know
/// their dead zone (`ns_tdz_flag`).
/// Every other static object — one nobody's own module claims — lands
/// after every module's statements, as before. A candidate's object
/// goes at the program's head whether or not its module claims it: a
/// module in the candidate's cycle may sit in front of the candidate's
/// own section and read the object in its body.
///
/// A candidate whose link fails (`Poisoned::mints_eval`) gets no
/// object: its fields may name a binding never landed. An alias that
/// shares it binds `undefined` instead, as a failing deferred group's
/// importers do (`defer_phase::land_groups`). Nor does one
/// whose module's object exists under an earlier alias
/// ([`shared_object`]).
pub(super) fn materialize_pending_namespaces(
    ast: &mut Ast,
    injections: &mut Vec<Stmt>,
    ns: &NsTables,
    section_start: &HashMap<PathBuf, usize>,
    graph: &ModuleGraph,
    poisoned: &Poisoned,
) {
    let own_start = own_starts(ns, section_start, graph);
    let mut heads: Vec<(usize, Stmt)> = Vec::new();
    // a candidate both walked and repeated takes the fields remembered
    // for its path
    let repeated = |alias: &String| ns.dyn_ns_repeat.iter().any(|(a, _)| a == alias);
    let accum_objects = (ns.order.iter().rev())
        .filter(|alias| !repeated(alias))
        .filter_map(|alias| Some((alias, ns.accums.get(alias)?.fields())));
    // the last repeat of an alias wins
    let repeats = &ns.dyn_ns_repeat;
    let repeat_objects = (repeats.iter().enumerate())
        .filter(|(i, (alias, _))| !repeats[i + 1..].iter().any(|(a, _)| a == alias))
        .map(|(_, (alias, fields))| (alias, &fields[..]));
    for (alias, fields) in accum_objects.chain(repeat_objects) {
        let candidate = alias.starts_with("__dyn_ns_");
        if candidate && !poisoned.mints_eval(alias) {
            // the module never evaluates, but a function it declares
            // still names the object through an alias of its own or of
            // a module in its cycle: that alias reads `undefined`
            if ns.shared.iter().any(|(_, first)| first == alias) {
                heads.push((0, undefined_any(ast, alias)));
            }
            continue;
        }
        if candidate && shared_object(&ns.dyn_ns_shared, poisoned, alias).is_some() {
            continue;
        }
        let sorted = sorted_exports(fields);
        let obj_id = namespace_objlit_expr(ast, &sorted);
        // §10.4.6.8 — mark the binding so a member miss on it answers
        // undefined instead of the anonymous-struct typo reject.
        ast.namespace_bindings.insert(alias.clone(), sorted);
        let decl = Stmt::LetDecl {
            mutable: false,
            name: alias.clone(),
            type_ann: None,
            init: obj_id,
            is_var: false,
        };
        match own_start.get(alias.as_str()) {
            _ if candidate => heads.push((0, decl)),
            Some(&at) => heads.push((at, decl)),
            None => injections.push(decl),
        }
    }
    // back to front, so an earlier insertion never moves a later index;
    // two objects at one section keep their reverse-discovery order
    heads.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    for (at, decl) in heads {
        injections.insert(at, decl);
    }
}

/// Per alias, the section its object goes in front of.
fn own_starts<'a>(
    ns: &'a NsTables,
    section_start: &HashMap<PathBuf, usize>,
    graph: &ModuleGraph,
) -> HashMap<&'a str, usize> {
    // a module's section, or the section of a module reaching it through
    // its requests that runs first (an import cycle), whichever is
    // earlier: the reader may get the object through a chain of
    // re-exports (`export * as ns`) rather than requesting the module.
    // Walked from the earliest section on, the first walk to reach a
    // module carries its earliest reader.
    let mut by_start: Vec<(&PathBuf, usize)> =
        section_start.iter().map(|(p, &at)| (p, at)).collect();
    by_start.sort_by_key(|&(_, at)| at);
    let mut first_reader: HashMap<&PathBuf, usize> = HashMap::new();
    let mut seen: HashSet<&PathBuf> = HashSet::new();
    for (root, at) in by_start {
        let mut stack = vec![root];
        while let Some(m) = stack.pop() {
            if !seen.insert(m) {
                continue;
            }
            if section_start.contains_key(m) {
                first_reader.insert(m, at);
            }
            stack.extend(graph.eval_requests(m));
        }
    }
    // one alias may name several modules' objects when modules spell
    // the same alias (a test harness and the module it wraps both say
    // `import * as ns`): the object then goes in front of the earliest
    // of their sections, ahead of every reader
    let mut own_start: HashMap<&'a str, usize> = HashMap::new();
    for (path, alias) in &ns.alias_by_path {
        if let Some(&at) = first_reader.get(path) {
            own_start
                .entry(alias.as_str())
                .and_modify(|first| *first = (*first).min(at))
                .or_insert(at);
        }
    }
    own_start
}

/// `let <alias>: any = undefined`.
fn undefined_any(ast: &mut Ast, alias: &str) -> Stmt {
    Stmt::LetDecl {
        mutable: false,
        name: alias.to_string(),
        type_ann: Some(kw::any()),
        init: ast.add_expr(Expr::Ident("undefined".to_string())),
        is_var: false,
    }
}

/// The earlier alias whose object an `import()` candidate answers
/// instead of one of its own (`NsTables::dyn_ns_shared`): §16.2.1.10
/// GetModuleNamespace is one object per module. `None` when the
/// candidate has its own — the earlier object's link failed and it was
/// never made.
pub(super) fn shared_object<'a>(
    shared: &'a HashMap<String, String>,
    poisoned: &Poisoned,
    alias: &str,
) -> Option<&'a str> {
    (shared.get(alias))
        .filter(|earlier| poisoned.mints_eval(earlier))
        .map(String::as_str)
}

/// `{ name1: local1, name2: local2, … }` — the namespace object literal
/// over an already-sorted export list; each value is an `Ident(local)`
/// naming an injected lib decl. Every field is recorded in
/// `ns_binding_fields`: the one over a mutable export lowers to a
/// cell over the export's slot, so the object reads the binding live
/// (§10.4.6.8) at every reflective face — the static `ns.x` read is
/// rewritten to the binding itself by `read_through_namespace`.
pub(super) fn namespace_objlit_expr(
    ast: &mut Ast,
    sorted: &[(String, String)],
) -> crate::ast::ExprId {
    let mut fields: Vec<(PropKey, crate::ast::ExprId)> = Vec::with_capacity(sorted.len());
    for (name, local) in sorted {
        let id = ast.add_expr(Expr::Ident(local.clone()));
        ast.ns_binding_fields.insert(id);
        fields.push((PropKey::from(name), id));
    }
    ast.add_expr(Expr::ObjectLit { fields })
}

/// §10.4.6.12 step 7 — the exports the object literal is built from,
/// sorted by CODE UNIT. The resolver discovers them in walk order,
/// but `[[OwnPropertyKeys]]` (§10.4.6.11) answers a SORTED copy and a
/// dynobj answers own-keys in insertion order, so the sort belongs at
/// the mint: one comparison per export at compile time, nothing at
/// run time.
///
/// Code unit, not `str`'s byte order. They agree across the BMP and
/// disagree above it — a supplementary character sorts before U+E000
/// as a surrogate pair and after it as UTF-8.
pub(super) fn sorted_exports(fields: &[(String, String)]) -> Vec<(String, String)> {
    let mut out = fields.to_vec();
    out.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
    out
}

/// §16.2.1.10 — a namespace object's property read is the export's
/// binding itself, live; the literal above holds the values it saw
/// when it ran. Every `<alias>.<field>` READ of a namespace alias
/// therefore becomes the landed binding's own name — unless some inner
/// scope rebinds the alias, or the member is written (`ns.x = v` is
/// the §10.4.6 TypeError, left to the object). The object remains for
/// reflection: `Object.keys(ns)`, `"x" in ns`, spread. A read under a
/// frame that binds the landed name, or the binding a repeat's alias
/// name follows to, keeps the member too: there the name is the
/// frame's own (`function g(x) { return ns.x }`).
///
/// That covers an `import()` candidate's object and every alias that
/// binds an object minted under another (`repeat_aliases`: a module in
/// the candidate's cycle saying `import * as ns`). The read has to be
/// the binding's own before the dead-zone passes run: a read of a
/// binding not yet initialized is a ReferenceError (§9.1.1.5.1), which
/// they raise only at the binding's own references — the closure flag,
/// and the counter of a binding initialized at its import.
pub(super) fn read_through_namespace(ast: &mut Ast, repeat_aliases: &[(String, String)]) {
    if ast.namespace_bindings.is_empty() {
        return;
    }
    let mut written: HashSet<ExprId> = HashSet::new();
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                written.insert(*target);
            }
            Expr::Delete { expr } => {
                written.insert(*expr);
            }
            _ => {}
        }
    }
    // alias → the alias its object was minted under
    let minted = ast.namespace_bindings.keys().map(|a| (a, a));
    let shared = (repeat_aliases.iter())
        .filter(|(_, first)| ast.namespace_bindings.contains_key(first))
        .map(|(later, first)| (later, first));
    let aliases: HashMap<String, String> = minted
        .chain(shared)
        .filter(|(a, _)| !super::repeat_request::rebound(ast, a))
        .map(|(a, first)| (a.clone(), first.clone()))
        .collect();
    let captured = captured::captured_reads(ast, &aliases, repeat_aliases);
    let mut rewrites: Vec<(ExprId, String)> = Vec::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let Expr::Member { obj, name } = e else {
            continue;
        };
        let eid = ExprId(i as u32);
        if written.contains(&eid) || captured.contains(&eid) {
            continue;
        }
        let Expr::Ident(alias) = ast.get_expr(*obj) else {
            continue;
        };
        let Some(first) = aliases.get(alias) else {
            continue;
        };
        if let Some((_, local)) = ast.namespace_bindings[first]
            .iter()
            .find(|(f, _)| f == name)
        {
            rewrites.push((eid, local.clone()));
        }
    }
    for (eid, local) in rewrites {
        ast.exprs[eid.0 as usize] = Expr::Ident(local);
    }
}

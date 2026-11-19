//! `TORAJS_ALIAS_CLASS_REPORT=1`: on stderr, per program, each store
//! the shadow census counted and each heap member read the checker
//! typed `any` for one, with the alias class of the expression it goes
//! through (`num_width::alias_view`), and whether the read would still
//! have to be `any` were the stores judged by class instead of by name:
//!
//! - `has-store`: a store of the member enters the read's class
//! - `open-escape`: some store of the member goes through an
//!   expression with no class, or one a value of unknown origin enters,
//!   and the read's class escapes
//! - `no-key`: the walk gave the read's receiver no key
//! - `in-copy`: the read sits in a clone the mono pass appended, whose
//!   expressions are new each round
//! - `recoverable`: none of these
//!
//! Every line starts `alias-class:`.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::spans::{Source, SpecSpans};
use crate::ast::{Ast, ExprId};
use crate::num_width::alias_view::{AliasView, take};

pub(super) fn print(ast: &Ast, specs: &SpecSpans) {
    let facts = &ast.accessor_field_names.shadowed;
    if facts.found.stored.is_empty() && facts.heap_reads.is_empty() {
        return;
    }
    let view = take().unwrap_or_default();
    let class = |e: Option<ExprId>| e.and_then(|e| view.class_of.get(&e));
    // (class, member) → the stores whose receiver is in that class
    let mut stores: HashMap<(&str, &str), ExprId> = HashMap::new();
    let mut open: HashSet<&str> = HashSet::new();
    let (mut open_n, mut no_key_n) = (0, 0);
    for s in &facts.store_sites {
        let c = class(s.recv);
        let is_open = c.is_none_or(|(_, c)| view.unknown.contains(c));
        if is_open {
            open.insert(s.name.as_str());
            open_n += 1;
        }
        no_key_n += c.is_none() as usize;
        if let Some((_, c)) = c {
            stores
                .entry((c.as_str(), s.name.as_str()))
                .or_insert(s.site);
        }
        let (key, cls) = c.map_or(("none", "none"), |(k, c)| (k.as_str(), c.as_str()));
        eprintln!(
            "alias-class: store name={} at={} fn={} chan={:?} origin={} key={key} class={cls} open={}",
            s.name,
            at(ast, &[Some(s.site), s.recv]),
            fn_of(&view, s.recv),
            s.chan,
            origin(specs, s.site),
            is_open as u8,
        );
    }
    let mut why_n: BTreeMap<&str, usize> = BTreeMap::new();
    for (read, obj, name) in &facts.heap_reads {
        let c = class(Some(*obj));
        let escapes = |c: &str| {
            let via = view
                .escaped
                .get(c)
                .map(|(e, k)| format!("{}/{k}", at(ast, &[Some(*e)])));
            via.or_else(|| {
                view.unknown
                    .contains(c)
                    .then(|| "unknown-origin".to_string())
            })
        };
        let (why, detail) = match c {
            None => ("no-key", String::new()),
            Some(_) if specs.owner(*read).is_some() => ("in-copy", origin(specs, *read)),
            Some((_, c)) => match stores.get(&(c.as_str(), name.as_str())) {
                Some(s) => ("has-store", at(ast, &[Some(*s)])),
                None => match open.contains(name.as_str()).then(|| escapes(c)).flatten() {
                    Some(via) => ("open-escape", via),
                    None => ("recoverable", String::new()),
                },
            },
        };
        *why_n.entry(why).or_default() += 1;
        let (key, cls) = c.map_or(("none", "none"), |(k, c)| (k.as_str(), c.as_str()));
        eprintln!(
            "alias-class: read name={name} at={} fn={} key={key} class={cls} why={why}{}{detail}",
            at(ast, &[Some(*read), Some(*obj)]),
            fn_of(&view, Some(*obj)),
            if detail.is_empty() { "" } else { ":" },
        );
    }
    let mut escaped: Vec<(&String, &(ExprId, String))> = view.escaped.iter().collect();
    escaped.sort_by(|a, b| a.0.cmp(b.0));
    for (c, (via, kind)) in &escaped {
        eprintln!(
            "alias-class: escape class={c} via={} kind={kind}",
            at(ast, &[Some(*via)])
        );
    }
    let n = |w: &str| why_n.get(w).copied().unwrap_or(0);
    eprintln!(
        "alias-class: summary stored={} stores={} open_stores={open_n} no_key_stores={no_key_n} reads={} recoverable={} has_store={} open_escape={} no_key={} in_copy={} escape_classes={}",
        facts.found.stored.len(),
        facts.store_sites.len(),
        facts.heap_reads.len(),
        n("recoverable"),
        n("has-store"),
        n("open-escape"),
        n("no-key"),
        n("in-copy"),
        escaped.len(),
    );
}

/// `line:col` of the first of `eids` the parser gave a span, else `-`.
fn at(ast: &Ast, eids: &[Option<ExprId>]) -> String {
    let span = (eids.iter().flatten())
        .filter_map(|e| ast.expr_spans.get(e.0 as usize))
        .find(|s| s.end > s.start);
    match span {
        Some(s) => {
            let (l, c) = ast.byte_to_line_col(s.start);
            format!("{l}:{c}")
        }
        None => "-".to_string(),
    }
}

fn fn_of(view: &AliasView, e: Option<ExprId>) -> &str {
    match e.and_then(|e| view.fns.get(&e)) {
        Some(f) if f.is_empty() => "<top>",
        Some(f) => f,
        None => "?",
    }
}

/// Which body `e` sits in: the program's own, or a clone the mono pass
/// appended; a specialization no lowered call reaches is marked so.
fn origin(specs: &SpecSpans, e: ExprId) -> String {
    match specs.owner(e) {
        None => "original".to_string(),
        Some(s) => match s.source {
            Source::Generic if specs.needed(&s.name) => format!("spec:{}", s.name),
            Source::Generic => format!("spec-unreached:{}", s.name),
            Source::Widen => format!("widen:{}", s.name),
            Source::CtorFace => format!("ctor-face:{}", s.name),
        },
    }
}

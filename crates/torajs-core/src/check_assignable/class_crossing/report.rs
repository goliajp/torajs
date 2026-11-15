//! `TORAJS_CROSSING_REPORT=1`: the round's crossings on stderr, each
//! with the expressions whose comparison noted it.
//!
//! A note is taken deep inside an assignability comparison, which knows
//! the two types and nothing of the program text, so the site is the
//! innermost expression being typed (or the value a [`at`] scope names)
//! when the note is taken; with none being typed, the last one typed.
//! The sites are kept only while the switch is on: with it off nothing
//! here records, and the notes the lowering reads are the same either
//! way.
//!
//! Only the literal `1` opens the switch, as with `TORAJS_TYPED_CENSUS`:
//! a misspelt switch reads as closed.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU8, Ordering};

use super::Notes;
use super::struct_shape::Crossed;
use crate::ast::{Ast, ExprId, PropKey};

/// What a site is recorded against.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Noted {
    /// a field-name sequence of `struct_crossings`
    Struct(Vec<PropKey>),
    /// (target class, source) of `class_crossings`
    Class(String, String),
}

/// Where a note was taken: the innermost expression (`ExprId.0`), and
/// the innermost one enclosing it that has a source span (the parser
/// gives one only to some expressions: a call has none).
type Site = (u32, Option<u32>);

/// Each note → the sites whose comparison took it (`None`: no
/// expression known).
pub(super) type Sites = BTreeMap<Noted, BTreeSet<Option<Site>>>;

const SWITCH: &str = "TORAJS_CROSSING_REPORT";

/// The switch, read once per process: 0 not yet read, 1 closed, 2 open.
/// A process-wide atomic rather than a thread local, so the check every
/// typed expression makes is a plain load (a thread-local access on
/// Mach-O goes through the TLV getter).
static ON: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// the expressions being typed, each with whether it has a span
    static STACK: RefCell<Vec<(u32, bool)>> = const { RefCell::new(Vec::new()) };
    static LAST: Cell<Option<Site>> = const { Cell::new(None) };
}

/// Whether the switch's value opens it.
pub(super) fn opens(value: Option<&str>) -> bool {
    value == Some("1")
}

/// Whether the report is on, the environment read once per process.
#[inline]
pub(crate) fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => read_switch(),
        v => v == 2,
    }
}

#[cold]
fn read_switch() -> bool {
    let b = opens(std::env::var(SWITCH).ok().as_deref());
    ON.store(if b { 2 } else { 1 }, Ordering::Relaxed);
    b
}

#[cfg(test)]
pub(super) fn force(b: bool) {
    ON.store(if b { 2 } else { 1 }, Ordering::Relaxed);
}

/// Run `f` with `eid` as the site of whatever it notes.
#[inline]
pub(crate) fn at<R>(ast: &Ast, eid: ExprId, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let spanned = (ast.expr_spans.get(eid.0 as usize)).is_some_and(|s| s.end > s.start);
    STACK.with(|s| s.borrow_mut().push((eid.0, spanned)));
    let r = f();
    let done = site();
    STACK.with(|s| s.borrow_mut().pop());
    LAST.with(|l| l.set(done));
    r
}

/// Run `f`, the typing of `eid`, outside any literal scope and with
/// `eid` as the site of what it notes.
#[inline]
pub(crate) fn typing<R>(ast: &Ast, eid: ExprId, f: impl FnOnce() -> R) -> R {
    at(ast, eid, || super::apart(f))
}

fn site() -> Option<Site> {
    let top = STACK.with(|s| {
        let s = s.borrow();
        let spanned = s.iter().rev().find(|e| e.1).map(|e| e.0);
        s.last().map(|e| (e.0, spanned))
    });
    top.or_else(|| LAST.with(Cell::get))
}

/// Record the current site against the note `noted` names.
#[inline]
pub(super) fn record(sites: &mut Sites, noted: impl FnOnce() -> Noted) {
    if on() {
        sites.entry(noted()).or_default().insert(site());
    }
}

/// Fold the class sites of `from` (a refused union member's notes,
/// whose class crossings stay) into `into`.
pub(super) fn keep_class_sites(into: &mut Sites, from: Sites) {
    for (k, v) in from {
        if matches!(k, Noted::Class(..)) {
            into.entry(k).or_default().extend(v);
        }
    }
}

/// The report: one line per note and site, then a summary line that is
/// printed even when nothing was noted.
pub(super) fn lines(ast: &Ast, n: &Notes) -> Vec<String> {
    let mut out = Vec::new();
    let mut each = |noted: Noted, head: String| {
        let sites = n.sites.get(&noted);
        let none = BTreeSet::from([None]);
        for s in sites.unwrap_or(&none) {
            out.push(format!("{head} at {}", site_text(ast, *s)));
        }
    };
    for (key, c) in &n.structs {
        let kind = match c {
            Crossed::All => "All".to_string(),
            Crossed::Fields(f) => format!("Fields{{{}}}", joined(f.iter())),
        };
        let head = format!("torajs-crossing struct [{}] {kind}", joined(key.iter()));
        each(Noted::Struct(key.clone()), head);
    }
    let mut pairs = 0;
    for (to, froms) in &n.crossings {
        for from in froms {
            pairs += 1;
            let head = format!("torajs-crossing class {to} <- {from}");
            each(Noted::Class(to.clone(), from.clone()), head);
        }
    }
    out.push(format!(
        "torajs-crossing-summary structs={} classes={pairs}",
        n.structs.len()
    ));
    out
}

fn joined<'a>(keys: impl Iterator<Item = &'a PropKey>) -> String {
    keys.map(|k| k.lossy().into_owned())
        .collect::<Vec<_>>()
        .join(",")
}

/// `line:col e#id `text`` for an expression of the entry file, `module@byte
/// e#id `text`` for one of an imported module; one with no span is named
/// `e#id {debug form}`, then `in` the nearest enclosing one that has.
fn site_text(ast: &Ast, site: Option<Site>) -> String {
    let Some((id, near)) = site else {
        return "?".to_string();
    };
    match near {
        Some(near) if near == id => spanned_text(ast, id),
        Some(near) => format!("{} in {}", unspanned(ast, id), spanned_text(ast, near)),
        None => unspanned(ast, id),
    }
}

/// Where the expression `eid` is written, as the report names a site.
#[cfg(any(debug_assertions, test))]
pub(crate) fn place(ast: &Ast, eid: ExprId) -> String {
    let spanned = |id: u32| (ast.expr_spans.get(id as usize)).is_some_and(|s| s.end > s.start);
    // the nearest enclosing expression with a span: a parent is
    // allocated after its children, and names each of them in its form
    let mut near = eid.0;
    while !spanned(near) {
        let child = format!("ExprId({near})");
        let parent = (near + 1..ast.exprs.len() as u32)
            .find(|p| format!("{:?}", ast.exprs[*p as usize]).contains(&child));
        match parent {
            Some(p) => near = p,
            None => break,
        }
    }
    site_text(ast, Some((eid.0, spanned(near).then_some(near))))
}

/// `e#id` and the node's debug form, for an expression with no span.
fn unspanned(ast: &Ast, id: u32) -> String {
    let form = (ast.exprs.get(id as usize)).map_or(String::new(), |e| format!("{e:?}"));
    format!("e#{id} {{{}}}", snippet(&form))
}

fn spanned_text(ast: &Ast, id: u32) -> String {
    let span = ast.expr_spans[id as usize];
    let (start, end) = (span.start as usize, span.end as usize);
    let (place, text) = if end <= ast.source.len() {
        let before = &ast.source.as_bytes()[..start];
        let line = before.iter().filter(|b| **b == b'\n').count() + 1;
        let col = start
            - before
                .iter()
                .rposition(|b| *b == b'\n')
                .map_or(0, |p| p + 1)
            + 1;
        (format!("{line}:{col}"), ast.source.get(start..end))
    } else {
        (format!("module@{start}"), ast.module_text.get(start..end))
    };
    format!("{place} e#{id} `{}`", snippet(text.unwrap_or("")))
}

/// `text` on one line, cut at 60 characters.
fn snippet(text: &str) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match one.char_indices().nth(60) {
        Some((i, _)) => format!("{}...", &one[..i]),
        None => one,
    }
}

#[cfg(test)]
mod tests;

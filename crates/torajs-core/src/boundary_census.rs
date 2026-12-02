//! `TORAJS_BOUNDARY_CENSUS`: how often the lowering emits each check or
//! conversion at a boundary where a value of unknown kind meets a typed
//! slot, per function, written when one compile's lowering ends.
//!
//! Each emission is noted by the lowering entry that makes it, under a
//! row id (`K1`..`K15` for the checks, `C1`..`C9` for the conversions,
//! a few more for the shapes counted alongside them, `FT` for each
//! slot whose kind is tested before typed code takes the value), not recovered
//! from kernel names in the SSA: one kernel serves several entries. A
//! kernel shared by entries records its caller's place too
//! (`#[track_caller]`), so one row splits by call point.
//!
//! The switch is read once per process. `1` writes to stderr; any
//! other non-empty value is a file the lines are appended to. With it
//! closed nothing is recorded and the lowering's output is the same.
//!
//! One line per (row, function, site, kind, entry):
//! `torajs-boundary-census\t<row>\t<function>\t<site>\t<kind>\t<entry>\t<count>`,
//! then one summary line that is written even when nothing was noted,
//! so an empty census reads apart from a dead switch.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::Write;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::ast::{Ast, ExprId};
use crate::ssa::Type;

mod ast_counts;

const SWITCH: &str = "TORAJS_BOUNDARY_CENSUS";

/// 0 not yet read, 1 closed, 2 open. An atomic rather than a thread
/// local: the check at every noting site stays a plain load.
static ON: AtomicU8 = AtomicU8::new(0);

/// (row, function, site, kind, entry)
type Key = (&'static str, String, Option<u32>, String, String);

thread_local! {
    static NOTES: RefCell<BTreeMap<Key, u64>> = const { RefCell::new(BTreeMap::new()) };
}

/// Whether the census is on, the environment read once per process.
#[inline]
pub(crate) fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => read_switch(),
        v => v == 2,
    }
}

#[cold]
fn read_switch() -> bool {
    let b = std::env::var(SWITCH).is_ok_and(|v| !v.is_empty());
    ON.store(if b { 2 } else { 1 }, Ordering::Relaxed);
    b
}

/// Note one emission of `row` in `func` at the expression `site`, for
/// a slot of `kind`. The entry is the place of the call that reached
/// the noting site.
#[inline]
#[track_caller]
pub(crate) fn note(row: &'static str, func: &str, site: Option<ExprId>, kind: &str) {
    if on() {
        record(row, func, site, kind, std::panic::Location::caller());
    }
}

/// [`note`] for a slot of SSA type `ty`.
#[inline]
#[track_caller]
pub(crate) fn note_ty(row: &'static str, func: &str, site: Option<ExprId>, ty: Type) {
    if on() {
        record(row, func, site, kind(ty), std::panic::Location::caller());
    }
}

#[cold]
fn record(
    row: &'static str,
    func: &str,
    site: Option<ExprId>,
    kind: &str,
    at: &std::panic::Location<'_>,
) {
    let file = at.file();
    let file = file.rsplit_once("/src/").map_or(file, |(_, f)| f);
    let entry = format!("{file}:{}", at.line());
    let key = (
        row,
        func.to_string(),
        site.map(|e| e.0),
        kind.to_string(),
        entry,
    );
    NOTES.with(|n| *n.borrow_mut().entry(key).or_default() += 1);
}

/// The kind of value a slot of `ty` holds, as the census names it.
pub(crate) fn kind(ty: Type) -> &'static str {
    match ty {
        Type::F64 | Type::I64 | Type::I32 => "number",
        Type::Str => "string",
        Type::Bool => "boolean",
        Type::BigInt => "bigint",
        Type::Obj(_) => "object",
        Type::Arr(_) => "array",
        Type::Closure(_) | Type::FnSig(_) => "function",
        Type::Any => "any",
        _ => "other",
    }
}

/// Forget what an earlier compile in this process noted.
pub(crate) fn begin() {
    if on() {
        NOTES.with(|n| n.borrow_mut().clear());
    }
}

/// Write what this compile noted, with the counts read off the AST.
pub(crate) fn finish(
    ast: &Ast,
    expr_types: &std::collections::HashMap<ExprId, crate::check::Type>,
) {
    if !on() {
        return;
    }
    let notes = NOTES.with(|n| std::mem::take(&mut *n.borrow_mut()));
    let parents = ast_counts::parents(ast);
    let mut out = String::new();
    let mut lines = 0usize;
    for ((row, func, site, kind, entry), count) in &notes {
        let at = site.map_or("-".to_string(), |s| site_text(ast, &parents, ExprId(s)));
        out.push_str(&format!(
            "torajs-boundary-census\t{row}\t{func}\t{at}\t{kind}\t{entry}\t{count}\n"
        ));
        lines += 1;
    }
    for (row, func, site, kind, count) in ast_counts::counts(ast, expr_types, &parents) {
        let at = site.map_or("-".to_string(), |s| site_text(ast, &parents, s));
        out.push_str(&format!(
            "torajs-boundary-census\t{row}\t{func}\t{at}\t{kind}\t-\t{count}\n"
        ));
        lines += 1;
    }
    out.push_str(&format!("torajs-boundary-census-summary\tlines={lines}\n"));
    let dest = std::env::var(SWITCH).unwrap_or_default();
    if dest == "1" {
        eprint!("{out}");
    } else {
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&dest);
        let written = file.and_then(|mut f| f.write_all(out.as_bytes()));
        if let Err(e) = written {
            eprintln!("{SWITCH}: cannot write {dest}: {e}");
        }
    }
}

/// `line:col` for an expression of the entry file, `module@byte` for
/// one of an injected module, read off the nearest enclosing
/// expression that has a span; `?` when none has.
fn site_text(ast: &Ast, parents: &[Option<ExprId>], eid: ExprId) -> String {
    let mut at = Some(eid);
    while let Some(e) = at {
        match ast.expr_spans.get(e.0 as usize) {
            Some(s) if s.end > s.start => return place(ast, s.start as usize),
            _ => at = parents.get(e.0 as usize).copied().flatten(),
        }
    }
    "?".to_string()
}

fn place(ast: &Ast, start: usize) -> String {
    if start >= ast.source.len() {
        return format!("module@{start}");
    }
    let before = &ast.source.as_bytes()[..start];
    let line = before.iter().filter(|b| **b == b'\n').count() + 1;
    let col = start
        - before
            .iter()
            .rposition(|b| *b == b'\n')
            .map_or(0, |p| p + 1)
        + 1;
    format!("{line}:{col}")
}

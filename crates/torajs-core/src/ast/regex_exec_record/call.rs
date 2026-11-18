//! The calls that fill a record, and which `match` calls may.
//!
//! `re.exec(s)` always may: exec is RegExpExec whatever the object's
//! flags say. `s.match(re)` is RegExpExec only when the flags hold no
//! `g` (§22.2.6.8), and the call is compiled from the flags the literal
//! spells, so a match entry stays only while that spelling is what the
//! object holds at every call:
//!
//! - the regex is an inline literal without `g` or `y`, or a top-level
//!   binding without `g` the [`super::super::regex_reinit`] judgment
//!   keeps — every read of it sits where nothing re-initialises it, and
//!   no own method takes its place;
//! - nothing in the program may reach `compile`
//!   ([`super::super::regex_compile_reach`]);
//! - no other literal in the program spells the same pattern and flags:
//!   two such literals may lower to one shared object, which a read
//!   through the other could re-initialise.
//!
//! A `y` literal answers from its own lastIndex, which a literal shared
//! the way the last point describes would carry over between sites, so
//! an inline one is left out; a binding's lastIndex is the binding's.

use std::collections::HashMap;

use super::super::{Ast, Expr, ExprId};

/// The regex a record call runs: a binding's name, or a literal the
/// call spells.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReRef<'a> {
    Name(&'a str),
    Lit(&'a str, &'a str),
}

/// `re.exec(subject)`, or `subject.match(re)` with `re` a name or a
/// literal.
#[derive(Clone, Copy)]
pub(super) struct RecordCall<'a> {
    pub(super) callee: ExprId,
    pub(super) re: ReRef<'a>,
    pub(super) subject: ExprId,
    pub(super) is_match: bool,
}

pub(super) fn record_call(ast: &Ast, e: ExprId) -> Option<RecordCall<'_>> {
    let Expr::Call { callee, args } = ast.get_expr(e) else {
        return None;
    };
    let Expr::Member { obj, name } = ast.get_expr(*callee) else {
        return None;
    };
    let [arg] = args.as_slice() else {
        return None;
    };
    let (re, subject, is_match) = match (name.as_str(), ast.get_expr(*obj), ast.get_expr(*arg)) {
        (_, _, Expr::Spread { .. }) => return None,
        ("exec", Expr::Ident(n), _) => (ReRef::Name(n.as_str()), *arg, false),
        ("match", _, Expr::Ident(n)) => (ReRef::Name(n.as_str()), *obj, true),
        ("match", _, Expr::Regex { pattern, flags }) => {
            (ReRef::Lit(pattern.as_str(), flags.as_str()), *obj, true)
        }
        _ => return None,
    };
    Some(RecordCall {
        callee: *callee,
        re,
        subject,
        is_match,
    })
}

/// Drop from `slots` every `.match` key whose call does not hold to the
/// rules above, and every key the match-length lane holds already.
pub(crate) fn admit_matches(
    ast: &Ast,
    slots: &mut HashMap<ExprId, u32>,
    match_len: &std::collections::HashSet<ExprId>,
) {
    slots.retain(|k, _| !match_len.contains(k));
    let is_match =
        |k: &ExprId| matches!(ast.get_expr(*k), Expr::Member { name, .. } if name == "match");
    if !slots.keys().any(is_match) {
        return;
    }
    if super::super::regex_compile_reach::compile_reachable(ast) {
        slots.retain(|k, _| !is_match(k));
        return;
    }
    let mut kept = None;
    slots.retain(|k, _| {
        if !is_match(k) {
            return true;
        }
        let Some((pattern, flags)) = literal_of(ast, *k, &mut kept) else {
            return false;
        };
        !flags.contains('g') && only_spelling(ast, pattern, flags)
    });
}

/// The pattern and flags the `.match` call at `callee` runs, when the
/// rules on the regex's own shape hold.
fn literal_of<'a>(
    ast: &'a Ast,
    callee: ExprId,
    kept: &mut Option<std::collections::HashSet<String>>,
) -> Option<(&'a str, &'a str)> {
    let call = ast.exprs.iter().find_map(|e| match e {
        Expr::Call { callee: c, args } if *c == callee => args.first().copied(),
        _ => None,
    })?;
    match ast.get_expr(call) {
        Expr::Regex { pattern, flags } if !flags.contains('y') => {
            Some((pattern.as_str(), flags.as_str()))
        }
        Expr::Ident(n) => {
            let kept = kept.get_or_insert_with(|| super::super::regex_reinit::judge(ast));
            if !kept.contains(n.as_str()) {
                return None;
            }
            super::super::regex_bound_name::toplevel_regex_init(ast, n)
        }
        _ => None,
    }
}

/// No literal but one spells `pattern` / `flags`.
fn only_spelling(ast: &Ast, pattern: &str, flags: &str) -> bool {
    ast.exprs
        .iter()
        .filter(|e| matches!(e, Expr::Regex { pattern: p, flags: f } if p == pattern && f == flags))
        .count()
        == 1
}

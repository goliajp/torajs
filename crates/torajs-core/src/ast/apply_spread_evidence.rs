//! Syntactic array evidence for the spread expanders (rotation 626).
//!
//! Every spread walk in this family — `apply_spread_args`'s
//! fixed-arity expansion, `xs.push(...src)`, the `Math.min/max`
//! reducer — reads its Ident source by INDEX, which is the spread's
//! meaning for an array and for nothing else. A generator object, a
//! Set, a string: indexed, they answer undefined (or a code unit),
//! and the §7.4 iteration the spread prescribes never happens —
//! `f(...gen)` on `function f(a, b)` read two undefineds and the
//! generator body never ran, the same hole rotation 625 closed for a
//! CALL source by hoisting `[...mk()]`.
//!
//! The walks run before the checker, so the only evidence is
//! syntactic: a binding whose declaration says "array" — an
//! annotation whose outermost type is an array, a rest parameter, or
//! an array-literal initializer (the hoist's own `__sps_N = [...src]`
//! temps included) on a name nothing ever assigns. An initializer
//! only describes the value until the first write, and an annotation
//! like `any` or `T[] | undefined` admits whatever is written, so
//! such a binding stays an array only while the name is never a
//! write target. A name bound anywhere without such evidence is not
//! evident (the walks are name-keyed, so one doubtful binding taints
//! the name).
//! A source that is not evident is hoisted into `[...src]` — one
//! copy, one §7.4 iteration — or, where the hoist abstains, left to
//! the runtime spread lane (`ssa_lower_call_spread`), which iterates.
//! An evident array keeps the zero-copy index expansion.

use super::ns_alias::walk_stmts;
use super::{Ast, Expr, Stmt};
use crate::ast::type_ann::array;
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

/// The names whose every binding is syntactically an array.
///
/// The write scan behind an initializer-only name runs on the first
/// question about such a name, so a program with no spread site to
/// ask about never pays for it.
pub(super) struct ArrayEvidence {
    seen: HashMap<String, Verdict>,
    /// the initializer-only names that something writes
    written: OnceCell<HashSet<String>>,
}

impl ArrayEvidence {
    /// `ast` is the module the evidence was collected from, as the
    /// asking pass sees it now; its rewrites add no writes to a
    /// user's name.
    pub(super) fn contains(&self, ast: &Ast, name: &str) -> bool {
        match self.seen.get(name) {
            Some(Verdict::Declared) => true,
            Some(Verdict::ByInit) => !self
                .written
                .get_or_init(|| written_names(ast, &self.seen))
                .contains(name),
            _ => false,
        }
    }

    #[cfg(test)]
    pub(super) fn of_declared(names: &[&str]) -> Self {
        Self {
            seen: names
                .iter()
                .map(|n| (n.to_string(), Verdict::Declared))
                .collect(),
            written: OnceCell::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Verdict {
    Declared,
    ByInit,
    Not,
}

/// [`collect_array_evident`] for the passes that ask only about the
/// source or the receiver of a spread argument: a module that holds no
/// spread has nothing to ask about, and its bindings are not read.
pub(super) fn evidence_for_spreads(ast: &Ast) -> ArrayEvidence {
    if !ast.exprs.iter().any(|e| matches!(e, Expr::Spread { .. })) {
        return ArrayEvidence {
            seen: HashMap::new(),
            written: OnceCell::new(),
        };
    }
    collect_array_evident(ast)
}

pub(super) fn collect_array_evident(ast: &Ast) -> ArrayEvidence {
    let mut seen: HashMap<String, Verdict> = HashMap::new();
    walk_stmts(&ast.stmts, &mut |s| match s {
        Stmt::LetDecl {
            name,
            type_ann,
            init,
            ..
        } => {
            let v = if type_ann.as_deref().is_some_and(ann_is_array) {
                Verdict::Declared
            } else if matches!(ast.get_expr(*init), Expr::Array(_)) {
                Verdict::ByInit
            } else {
                Verdict::Not
            };
            note(&mut seen, name, v);
        }
        Stmt::FnDecl { name, params, .. } => {
            note(&mut seen, name, Verdict::Not);
            for p in params {
                let is_array = p.is_rest || p.type_ann.as_deref().is_some_and(ann_is_array);
                note(&mut seen, &p.name, declared_if(is_array));
            }
        }
        // a catch binding holds whatever was thrown, a loop binding
        // whatever the source yields
        Stmt::Try {
            catch_param: Some(p),
            ..
        }
        | Stmt::ForOfSplitIter { var_name: p, .. }
        | Stmt::UsingDecl { name: p, .. } => note(&mut seen, p, Verdict::Not),
        Stmt::ForOf {
            var_name,
            var_type_ann,
            ..
        } => {
            let is_array = var_type_ann.as_deref().is_some_and(ann_is_array);
            note(&mut seen, var_name, declared_if(is_array));
        }
        Stmt::ImportDecl {
            default,
            namespace,
            named,
            type_named,
            ..
        } => {
            let bound = named
                .iter()
                .chain(type_named)
                .map(|(n, alias)| alias.as_ref().unwrap_or(n));
            for n in default.iter().chain(namespace).chain(bound) {
                note(&mut seen, n, Verdict::Not);
            }
        }
        _ => {}
    });
    // The arguments object itself: its `@@iterator` is
    // `%Array.prototype.values%` (§10.4.4.6/7 step 21), so reading it
    // by index IS its iteration — and the static faces leave a
    // `...arguments` spread for the expander to index-expand (the
    // rewrite to params / `__torajs_arguments` follows). A user
    // binding of that name (the sloppy shadow) is an ordinary local
    // and taints it like any other.
    seen.entry("arguments".to_string())
        .or_insert(Verdict::Declared);
    ArrayEvidence {
        seen,
        written: OnceCell::new(),
    }
}

fn declared_if(is_array: bool) -> Verdict {
    if is_array {
        Verdict::Declared
    } else {
        Verdict::Not
    }
}

/// One binding's verdict folded into the name's: any doubtful binding
/// taints the name, and one initializer-only binding makes the whole
/// name depend on its never being written.
fn note(seen: &mut HashMap<String, Verdict>, name: &str, v: Verdict) {
    let Some(slot) = seen.get_mut(name) else {
        seen.insert(name.to_string(), v);
        return;
    };
    *slot = match (*slot, v) {
        (Verdict::Not, _) | (_, Verdict::Not) => Verdict::Not,
        (Verdict::ByInit, _) | (_, Verdict::ByInit) => Verdict::ByInit,
        _ => Verdict::Declared,
    };
}

/// The initializer-only names that an assignment (compound, destructuring
/// and bare for-of / for-in heads all lower to one) or an update
/// expression writes anywhere in the module.
fn written_names(ast: &Ast, seen: &HashMap<String, Verdict>) -> HashSet<String> {
    let mut out = HashSet::new();
    for e in &ast.exprs {
        let (Expr::Assign { target, .. } | Expr::PostIncr { target, .. }) = e else {
            continue;
        };
        if let Expr::Ident(n) = ast.get_expr(*target)
            && seen.get(n) == Some(&Verdict::ByInit)
        {
            out.insert(n.clone());
        }
    }
    out
}

/// Whether the outermost type `ann` spells is an array: `T[]` (`(A |
/// B)[]` and tuples included — the parser spells a tuple as its
/// element array) or `Array<T>` / `ReadonlyArray<T>`. A union, a
/// nullable (`T[] | undefined`) or a function type returning an array
/// is not one: the canonical spelling wraps each of them in a marker
/// (`__union(..)`, `__undef(..)`, `__fn(..)->(..)`), so only a
/// trailing `[]` or a generic that closes at the very end is at the
/// top. Reading it by bracket depth keeps that true of a spelling
/// that did not go through the parser.
fn ann_is_array(ann: &str) -> bool {
    let t = ann.trim();
    let t = t.strip_prefix("readonly ").unwrap_or(t).trim_start();
    if has_top_level_operator(t) {
        return false;
    }
    if array::suffix_array_elem(t).is_some_and(|e| !e.is_empty()) {
        return true;
    }
    ["Array<", "ReadonlyArray<"]
        .iter()
        .any(|head| t.starts_with(head) && closes_at_end(&t[head.len() - 1..]))
}

/// A `|`, `&` or arrow outside every bracket pair of `t`.
fn has_top_level_operator(t: &str) -> bool {
    let mut depth = 0i32;
    let mut prev = ' ';
    for c in t.chars() {
        match c {
            '(' | '[' | '<' | '{' => depth += 1,
            '>' if prev == '=' || prev == '-' => {
                if depth == 0 {
                    return true;
                }
            }
            ')' | ']' | '>' | '}' => depth -= 1,
            '|' | '&' if depth == 0 => return true,
            _ => {}
        }
        prev = c;
    }
    false
}

/// Whether the `<` that opens `t` is closed by its last character.
fn closes_at_end(t: &str) -> bool {
    let mut depth = 0i32;
    for (i, c) in t.char_indices() {
        match c {
            '(' | '[' | '<' | '{' => depth += 1,
            ')' | ']' | '>' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return i + c.len_utf8() == t.len();
                }
            }
            _ => {}
        }
    }
    false
}

#[cfg(test)]
#[path = "apply_spread_evidence_tests.rs"]
mod tests;

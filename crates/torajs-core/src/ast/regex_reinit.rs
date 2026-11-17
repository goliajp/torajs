//! Which top-level regex bindings still hold the object their literal
//! made, unchanged, at every read. Annex B §B.2.4.1 `compile`
//! re-initialises a RegExp in place — its source, flags and capture
//! count — so a call reading the literal's pattern off the declaration
//! is only right when no `compile` can reach the object.
//!
//! The answer is computed once, at the start of closure-parameter
//! inference, and every static reader of a replace pattern (callback
//! annotations, the inline walk, the typed callback ABI) reads the
//! same answer: two of them disagreeing on the capture count would
//! misplace the callback's parameters.
//!
//! A binding keeps its literal when all of these hold:
//! - nothing in the program spells `compile` (a member name, a string,
//!   an identifier);
//! - every read of the name sits where nothing can reach `compile`
//!   through it: the receiver of an `exec` / `test` / `toString` call,
//!   the first argument of a `match` / `matchAll` / `replace` /
//!   `replaceAll` / `search` / `split` call, `lastIndex` read or
//!   written, or a flag accessor read;
//! - the program declares no method of its own under the name of the
//!   call that takes it as the first argument;
//! - the name is not exported, neither by the entry nor by a lib
//!   section the resolver spliced in.

use super::{Ast, Expr, ExprId, Stmt, stmts_flat};
use std::collections::{HashMap, HashSet};

/// The module-level facts the judgment reads, recorded before the
/// export wrappers come off, and the judgment itself.
#[derive(Debug, Clone, Default)]
pub struct RegexReinit {
    /// `None` until computed; then the names that keep their literal.
    kept: Option<HashSet<String>>,
    /// Top-level names a spliced lib section declares.
    pub(crate) lib_decls: HashSet<String>,
    /// Names the entry module exports.
    pub(crate) entry_exports: HashSet<String>,
}

impl RegexReinit {
    /// Whether `name` keeps its literal; `false` before the judgment ran.
    pub(crate) fn keeps_literal(&self, name: &str) -> bool {
        self.kept.as_ref().is_some_and(|k| k.contains(name))
    }
}

/// Methods that take the regex as their first argument.
const ARG_METHODS: [&str; 6] = [
    "match",
    "matchAll",
    "replace",
    "replaceAll",
    "search",
    "split",
];

/// Methods the regex itself answers as a call receiver.
const RECV_METHODS: [&str; 3] = ["exec", "test", "toString"];

const FLAG_PROPS: [&str; 9] = [
    "source",
    "flags",
    "global",
    "ignoreCase",
    "multiline",
    "sticky",
    "unicode",
    "dotAll",
    "hasIndices",
];

/// Judge every candidate binding once; later calls keep the first answer.
pub(crate) fn settle(ast: &mut Ast) {
    if ast.regex_reinit.kept.is_some() {
        return;
    }
    let kept = judge(ast);
    ast.regex_reinit.kept = Some(kept);
}

/// Record the top-level names of the lib sections about to be spliced
/// in front of the entry.
pub(crate) fn note_lib_decls(ast: &mut Ast, injections: &[Stmt]) {
    for s in stmts_flat(injections) {
        let s = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => inner.as_ref(),
            s => s,
        };
        let inner: Vec<&Stmt> = match s {
            Stmt::Multi(v) => stmts_flat(v),
            s => vec![s],
        };
        for d in inner {
            if let Stmt::LetDecl { name, .. } = d {
                ast.regex_reinit.lib_decls.insert(name.clone());
            }
        }
    }
}

/// Record the names an entry statement exports, before the wrapper
/// comes off.
pub(crate) fn note_entry_export(ast: &mut Ast, s: &Stmt) {
    let Stmt::ExportDecl {
        inner,
        named,
        default_expr,
        ..
    } = s
    else {
        return;
    };
    if let Some(inner) = inner {
        for d in stmts_flat(std::slice::from_ref(inner.as_ref())) {
            if let Stmt::LetDecl { name, .. } = d {
                ast.regex_reinit.entry_exports.insert(name.clone());
            }
        }
    }
    for (orig, _) in named {
        ast.regex_reinit.entry_exports.insert(orig.clone());
    }
    if let Some(e) = default_expr
        && let Expr::Ident(n) = ast.get_expr(*e)
    {
        ast.regex_reinit.entry_exports.insert(n.clone());
    }
}

fn judge(ast: &Ast) -> HashSet<String> {
    let candidates: HashSet<&str> = super::toplevel_stmts_flat(ast)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::LetDecl {
                name,
                init,
                mutable: false,
                is_var: false,
                ..
            } if matches!(ast.get_expr(*init), Expr::Regex { .. }) => Some(name.as_str()),
            _ => None,
        })
        .collect();
    // only the replace lane reads the answer
    let replace_called = ast.exprs.iter().any(
        |e| matches!(e, Expr::Member { name, .. } if name == "replace" || name == "replaceAll"),
    );
    if candidates.is_empty() || !replace_called {
        return HashSet::new();
    }
    let facts = Facts::scan(ast);
    if facts.compile_spelled {
        return HashSet::new();
    }
    let mut safe_refs: HashMap<ExprId, u32> = HashMap::new();
    let mut unsafe_names: HashSet<&str> = HashSet::new();
    for (i, e) in ast.exprs.iter().enumerate() {
        let parent = ExprId(i as u32);
        for (child, safe) in classify_children(ast, &facts, parent, e) {
            let Expr::Ident(n) = ast.get_expr(child) else {
                continue;
            };
            if !candidates.contains(n.as_str()) {
                continue;
            }
            if safe {
                *safe_refs.entry(child).or_default() += 1;
            } else {
                unsafe_names.insert(n.as_str());
            }
        }
    }
    // a read no expression holds in a safe slot — a statement's own
    // expression, a side table's — is unsafe
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Ident(n) = e
            && candidates.contains(n.as_str())
            && !safe_refs.contains_key(&ExprId(i as u32))
        {
            unsafe_names.insert(n.as_str());
        }
    }
    candidates
        .into_iter()
        .filter(|n| {
            !unsafe_names.contains(n)
                && !ast.regex_reinit.lib_decls.contains(*n)
                && !ast.regex_reinit.entry_exports.contains(*n)
        })
        .map(String::from)
        .collect()
}

/// The program-wide facts one pass over the arena gathers.
#[derive(Default)]
struct Facts<'a> {
    compile_spelled: bool,
    /// `ARG_METHODS` names the program declares as a property or method
    claimed: HashSet<&'a str>,
    /// member nodes written by an assignment or an update
    written: HashSet<ExprId>,
    deleted: HashSet<ExprId>,
    callees: HashSet<ExprId>,
}

impl<'a> Facts<'a> {
    fn scan(ast: &'a Ast) -> Self {
        let mut f = Facts::default();
        for e in &ast.exprs {
            match e {
                Expr::Ident(n) if n == "compile" => f.compile_spelled = true,
                Expr::String(s) if s.as_bytes() == b"compile" => f.compile_spelled = true,
                Expr::Member { name, .. } | Expr::OptChain { name, .. } if name == "compile" => {
                    f.compile_spelled = true;
                }
                Expr::ObjectLit { fields } => {
                    for (k, _) in fields {
                        f.claim(k.as_wtf8().as_bytes());
                    }
                }
                Expr::Assign { target, .. } => {
                    f.written.insert(*target);
                    f.claim_member(ast, *target);
                }
                Expr::PostIncr { target, .. } => {
                    f.written.insert(*target);
                }
                Expr::Delete { expr } => {
                    f.deleted.insert(*expr);
                }
                Expr::Call { callee, args } => {
                    f.callees.insert(*callee);
                    if let Expr::Member { name, .. } = ast.get_expr(*callee)
                        && name == "defineProperty"
                    {
                        for a in args {
                            if let Expr::String(s) = ast.get_expr(*a) {
                                f.claim(s.as_bytes());
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        for s in super::toplevel_stmts_flat(ast) {
            match s {
                Stmt::FnDecl { name, .. } => f.claim_class_method(name),
                Stmt::ClassDecl {
                    methods,
                    static_methods,
                    ..
                } => {
                    for m in methods.iter().chain(static_methods) {
                        f.claim(m.name.as_wtf8().as_bytes());
                    }
                }
                _ => {}
            }
        }
        f
    }

    fn claim(&mut self, key: &[u8]) {
        if let Some(m) = ARG_METHODS.iter().find(|m| m.as_bytes() == key) {
            self.claimed.insert(*m);
        }
    }

    fn claim_member(&mut self, ast: &Ast, target: ExprId) {
        match ast.get_expr(target) {
            Expr::Member { name, .. } => self.claim(name.as_bytes()),
            Expr::Index { index, .. } => {
                if let Expr::String(s) = ast.get_expr(*index) {
                    self.claim(s.as_bytes());
                }
            }
            _ => {}
        }
    }

    /// A class method lands as `__cm_<C>__<m>` / `__sm_<C>__<m>`, an
    /// accessor with a `_get` / `_set` suffix.
    fn claim_class_method(&mut self, fn_name: &str) {
        if !(fn_name.starts_with("__cm_") || fn_name.starts_with("__sm_")) {
            return;
        }
        let base = fn_name
            .strip_suffix("_get")
            .or_else(|| fn_name.strip_suffix("_set"))
            .unwrap_or(fn_name);
        for m in ARG_METHODS {
            if base.ends_with(&format!("__{m}")) {
                self.claimed.insert(m);
            }
        }
    }
}

/// Each child of `parent` that a read of a candidate can be, with
/// whether that slot is safe.
fn classify_children(ast: &Ast, f: &Facts<'_>, parent: ExprId, e: &Expr) -> Vec<(ExprId, bool)> {
    match e {
        Expr::Member { obj, name } => vec![(*obj, member_safe(f, parent, name))],
        Expr::Call { callee, args } => {
            let arg_method = match ast.get_expr(*callee) {
                Expr::Member { name, .. } => ARG_METHODS
                    .iter()
                    .any(|m| *m == name.as_str() && !f.claimed.contains(*m)),
                _ => false,
            };
            let mut v = vec![(*callee, false)];
            v.extend(
                args.iter()
                    .enumerate()
                    .map(|(i, a)| (*a, i == 0 && arg_method)),
            );
            v
        }
        _ => super::desugar_with::walk::expr_children(ast, parent)
            .into_iter()
            .map(|c| (c, false))
            .collect(),
    }
}

/// Whether `<candidate>.<name>` at `member` leaves the object as it is.
fn member_safe(f: &Facts<'_>, member: ExprId, name: &str) -> bool {
    if f.deleted.contains(&member) {
        return false;
    }
    if name == "lastIndex" {
        return true;
    }
    if f.written.contains(&member) {
        return false;
    }
    FLAG_PROPS.contains(&name) || RECV_METHODS.contains(&name) && f.callees.contains(&member)
}

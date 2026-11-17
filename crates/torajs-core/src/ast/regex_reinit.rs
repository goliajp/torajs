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
use std::collections::HashSet;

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
    let mut candidates: Vec<&str> = Vec::new();
    for s in super::toplevel_stmts_flat(ast) {
        if let Stmt::LetDecl {
            name,
            init,
            mutable: false,
            is_var: false,
            ..
        } = s
            && matches!(ast.get_expr(*init), Expr::Regex { .. })
            && !candidates.contains(&name.as_str())
        {
            candidates.push(name.as_str());
        }
    }
    // only the replace lane reads the answer
    let replace_called = ast.exprs.iter().any(
        |e| matches!(e, Expr::Member { name, .. } if name == "replace" || name == "replaceAll"),
    );
    if candidates.is_empty() || !replace_called {
        return HashSet::new();
    }
    let Some(unsafe_names) = Scan::run(ast, &candidates) else {
        return HashSet::new();
    };
    candidates
        .into_iter()
        .zip(unsafe_names)
        .filter(|(n, bad)| {
            !bad && !ast.regex_reinit.lib_decls.contains(*n)
                && !ast.regex_reinit.entry_exports.contains(*n)
        })
        .map(|(n, _)| String::from(n))
        .collect()
}

/// Per-expression flags, indexed by `ExprId`.
const WRITTEN: u8 = 1;
const DELETED: u8 = 2;
const CALLEE: u8 = 4;
/// a read of a candidate some expression holds in a safe slot
const SAFE_HELD: u8 = 8;

/// One pass over the arena: the program-wide facts and every slot that
/// holds a read of a candidate. A slot whose verdict needs a fact the
/// rest of the arena may still supply is kept for after the pass.
struct Scan<'a> {
    ast: &'a Ast,
    candidates: &'a [&'a str],
    flags: Vec<u8>,
    compile_spelled: bool,
    /// bit `i` set: the program declares `ARG_METHODS[i]` itself
    claimed: u8,
    /// per candidate
    unsafe_names: Vec<bool>,
    /// every read of a candidate: (the read, its candidate)
    reads: Vec<(ExprId, usize)>,
    /// `<read>.<name>`: (the member, the read, its candidate, name)
    members: Vec<(ExprId, ExprId, usize, &'a str)>,
    /// first argument of an `ARG_METHODS` call: (the read, its
    /// candidate, the method's index)
    first_args: Vec<(ExprId, usize, usize)>,
}

impl<'a> Scan<'a> {
    /// The candidates that some read leaves unsafe, `None` when the
    /// program spells `compile`.
    fn run(ast: &'a Ast, candidates: &'a [&'a str]) -> Option<Vec<bool>> {
        let mut s = Scan {
            ast,
            candidates,
            flags: vec![0; ast.exprs.len()],
            compile_spelled: false,
            claimed: 0,
            unsafe_names: vec![false; candidates.len()],
            reads: Vec::new(),
            members: Vec::new(),
            first_args: Vec::new(),
        };
        for (i, e) in ast.exprs.iter().enumerate() {
            let id = ExprId(i as u32);
            s.fact(e);
            s.classify(id, e);
        }
        if s.compile_spelled {
            return None;
        }
        s.claim_toplevel();
        for &(member, read, c, name) in &s.members {
            if member_safe(s.flags[member.0 as usize], name) {
                s.flags[read.0 as usize] |= SAFE_HELD;
            } else {
                s.unsafe_names[c] = true;
            }
        }
        for &(read, c, m) in &s.first_args {
            if s.claimed & (1 << m) == 0 {
                s.flags[read.0 as usize] |= SAFE_HELD;
            } else {
                s.unsafe_names[c] = true;
            }
        }
        // a read no expression holds in a safe slot — a statement's own
        // expression, a side table's — is unsafe
        for &(read, c) in &s.reads {
            if s.flags[read.0 as usize] & SAFE_HELD == 0 {
                s.unsafe_names[c] = true;
            }
        }
        Some(s.unsafe_names)
    }

    fn fact(&mut self, e: &'a Expr) {
        match e {
            Expr::Ident(n) if n == "compile" => self.compile_spelled = true,
            Expr::String(s) if s.as_bytes() == b"compile" => self.compile_spelled = true,
            Expr::Member { name, .. } | Expr::OptChain { name, .. } if name == "compile" => {
                self.compile_spelled = true;
            }
            Expr::ObjectLit { fields } => {
                for (k, _) in fields {
                    self.claim(k.as_wtf8().as_bytes());
                }
            }
            Expr::Assign { target, .. } => {
                self.flags[target.0 as usize] |= WRITTEN;
                self.claim_member(*target);
            }
            Expr::PostIncr { target, .. } => self.flags[target.0 as usize] |= WRITTEN,
            Expr::Delete { expr } => self.flags[expr.0 as usize] |= DELETED,
            Expr::Call { callee, args } => {
                self.flags[callee.0 as usize] |= CALLEE;
                if let Expr::Member { name, .. } = self.ast.get_expr(*callee)
                    && name == "defineProperty"
                {
                    for a in args {
                        if let Expr::String(s) = self.ast.get_expr(*a) {
                            self.claim(s.as_bytes());
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Record each slot of `e` that holds a read of a candidate, and
    /// `e` itself when it is one.
    fn classify(&mut self, id: ExprId, e: &'a Expr) {
        let (ast, cands) = (self.ast, self.candidates);
        match e {
            Expr::Ident(_) => {
                if let Some(c) = candidate(ast, cands, id) {
                    self.reads.push((id, c));
                }
            }
            Expr::Member { obj, name } => {
                if let Some(c) = candidate(ast, cands, *obj) {
                    self.members.push((id, *obj, c, name.as_str()));
                }
            }
            Expr::Call { callee, args } => {
                if let Some(c) = candidate(ast, cands, *callee) {
                    self.unsafe_names[c] = true;
                }
                let method = match ast.get_expr(*callee) {
                    Expr::Member { name, .. } => {
                        ARG_METHODS.iter().position(|m| *m == name.as_str())
                    }
                    _ => None,
                };
                for (i, a) in args.iter().enumerate() {
                    let Some(c) = candidate(ast, cands, *a) else {
                        continue;
                    };
                    match method {
                        Some(m) if i == 0 => self.first_args.push((*a, c, m)),
                        _ => self.unsafe_names[c] = true,
                    }
                }
            }
            _ => {
                let unsafe_names = &mut self.unsafe_names;
                super::desugar_with::walk::for_each_expr_child(ast, id, |ch| {
                    if let Some(c) = candidate(ast, cands, ch) {
                        unsafe_names[c] = true;
                    }
                });
            }
        }
    }

    fn claim_toplevel(&mut self) {
        for s in super::toplevel_stmts_flat(self.ast) {
            match s {
                Stmt::FnDecl { name, .. } => self.claim_class_method(name),
                Stmt::ClassDecl {
                    methods,
                    static_methods,
                    ..
                } => {
                    for m in methods.iter().chain(static_methods) {
                        self.claim(m.name.as_wtf8().as_bytes());
                    }
                }
                _ => {}
            }
        }
    }

    fn claim(&mut self, key: &[u8]) {
        if let Some(i) = ARG_METHODS.iter().position(|m| m.as_bytes() == key) {
            self.claimed |= 1 << i;
        }
    }

    fn claim_member(&mut self, target: ExprId) {
        match self.ast.get_expr(target) {
            Expr::Member { name, .. } => self.claim(name.as_bytes()),
            Expr::Index { index, .. } => {
                if let Expr::String(s) = self.ast.get_expr(*index) {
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
        for (i, m) in ARG_METHODS.iter().enumerate() {
            if base.ends_with(&format!("__{m}")) {
                self.claimed |= 1 << i;
            }
        }
    }
}

/// Which candidate `id` reads, if it is a bare name of one.
fn candidate(ast: &Ast, candidates: &[&str], id: ExprId) -> Option<usize> {
    match ast.get_expr(id) {
        Expr::Ident(n) => candidates.iter().position(|c| *c == n.as_str()),
        _ => None,
    }
}

/// Whether `<candidate>.<name>` at a member with `flags` leaves the
/// object as it is.
fn member_safe(flags: u8, name: &str) -> bool {
    if flags & DELETED != 0 {
        return false;
    }
    if name == "lastIndex" {
        return true;
    }
    if flags & WRITTEN != 0 {
        return false;
    }
    FLAG_PROPS.contains(&name) || RECV_METHODS.contains(&name) && flags & CALLEE != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(src: &str) -> Ast {
        let tokens = crate::lexer::tokenize(src).expect("lex");
        crate::parser::parse(src, &tokens).expect("parse")
    }

    fn kept(ast: &Ast) -> Vec<String> {
        let mut k: Vec<String> = judge(ast).into_iter().collect();
        k.sort();
        k
    }

    const BASE: &str = "const re = /a(b)/g\nconst q = /c/\nlet s = 'abc'\n\
        let r = s.replace(re, 'x')\nlet t = re.test(s)\nre.lastIndex = 0\n";

    #[test]
    fn safe_reads_keep_the_literal() {
        assert_eq!(kept(&parse(BASE)), ["q", "re"]);
    }

    #[test]
    fn any_unsafe_read_drops_the_name() {
        for tail in [
            "let u = [re]",
            "let u = re?.source",
            "let u = s.indexOf(re)",
            "let u = s.replace(s, re)",
            "let u = re.exec",
            "delete re.lastIndex",
            "re.source = 'x'",
        ] {
            assert_eq!(kept(&parse(&format!("{BASE}{tail}\n"))), ["q"], "{tail}");
        }
    }

    #[test]
    fn compile_or_an_own_method_drops_every_name() {
        assert!(kept(&parse(&format!("{BASE}let c = 'compile'\n"))).is_empty());
        let own = format!("{BASE}let o = {{ replace: 1 }}\n");
        assert_eq!(kept(&parse(&own)), ["q"]);
    }

    #[test]
    fn a_read_shared_with_an_unsafe_slot_is_unsafe() {
        let mut ast = parse(&format!("{BASE}let u = [0]\n"));
        let read = (ast.exprs.iter())
            .find_map(|e| match e {
                Expr::Call { args, .. } if args.len() == 2 => Some(args[0]),
                _ => None,
            })
            .expect("replace call");
        assert!(matches!(ast.get_expr(read), Expr::Ident(n) if n == "re"));
        let arr = (ast.exprs.iter_mut())
            .find_map(|e| match e {
                Expr::Array(items) => Some(items),
                _ => None,
            })
            .expect("array");
        arr[0] = read;
        assert_eq!(kept(&ast), ["q"]);
    }
}

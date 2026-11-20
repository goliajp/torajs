//! The types the declaration files of a program's JavaScript modules
//! give their exports, and where tsc reads a call at them.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use crate::ast::{Expr, ExprId, Stmt};

#[derive(PartialEq, Debug, Clone, Default)]
pub struct DeclaredFaces {
    /// The type a declaration file gives each exported top-level
    /// declaration of its module, by the name the declaration landed
    /// under, as the annotation spells it. It types nothing: the checker
    /// holds a call of one to the declared signature, as tsc does, and
    /// the lowering never reads it.
    pub fns: HashMap<String, String>,
    /// The arena ranges parsed from TypeScript source. tsc reads no
    /// JavaScript file it has a declaration file for, and checks no call
    /// in a JavaScript file, so only an expression in one of these is
    /// held to a declared signature.
    pub typescript: Vec<Range<u32>>,
    /// The arena ranges parsed from JavaScript source (`.js`, `.mjs`,
    /// `.cjs`, `.jsx`), where a host global the target lacks is an
    /// unresolvable reference rather than a compile error.
    pub javascript: Vec<Range<u32>>,
    /// The callee of each call in TypeScript source through one of the
    /// module's named import bindings, with the binding as the source
    /// spells it: the module merge may rename it apart from another
    /// module's name (`__m1_hi`), and a refused call names it as written.
    pub callees: HashMap<u32, String>,
}

impl DeclaredFaces {
    /// Record the arena range `exprs` of `arena` as parsed from the
    /// TypeScript module whose statements are `stmts`.
    pub fn typescript_source(&mut self, exprs: Range<usize>, arena: &[Expr], stmts: &[Stmt]) {
        self.typescript.push(exprs.start as u32..exprs.end as u32);
        let bindings: HashSet<&str> = (stmts.iter())
            .filter_map(|s| match s {
                Stmt::ImportDecl { named, .. } => Some(named),
                _ => None,
            })
            .flatten()
            .map(|(orig, alias)| alias.as_deref().unwrap_or(orig))
            .collect();
        if bindings.is_empty() {
            return;
        }
        for e in &arena[exprs] {
            if let Expr::Call { callee, .. } = e
                && let Some(Expr::Ident(n)) = arena.get(callee.0 as usize)
                && bindings.contains(n.as_str())
            {
                self.callees.insert(callee.0, n.clone());
            }
        }
    }

    /// Record the arena range `exprs` as parsed from a JavaScript module.
    pub fn javascript_source(&mut self, exprs: Range<usize>) {
        self.javascript.push(exprs.start as u32..exprs.end as u32);
    }

    /// Record the clone `new` of `old` as parsed from JavaScript when
    /// `old` was: a desugar's copy of a body reads in its source's
    /// dialect. Consecutive clones extend one range.
    pub fn javascript_clone(&mut self, old: ExprId, new: ExprId) {
        if !self.in_javascript(old) {
            return;
        }
        match self.javascript.last_mut() {
            Some(r) if r.end == new.0 => r.end += 1,
            _ => self.javascript.push(new.0..new.0 + 1),
        }
    }

    /// The name the source spells the callee `callee` with, when it
    /// calls through an import binding of a TypeScript module.
    pub fn spelled(&self, callee: ExprId) -> Option<&str> {
        self.callees.get(&callee.0).map(String::as_str)
    }

    /// Whether `eid` was parsed from TypeScript source.
    pub fn in_typescript(&self, eid: ExprId) -> bool {
        self.typescript.iter().any(|r| r.contains(&eid.0))
    }

    /// Whether `eid` was parsed from JavaScript source.
    pub fn in_javascript(&self, eid: ExprId) -> bool {
        self.javascript.iter().any(|r| r.contains(&eid.0))
    }
}

//! Which of the tracked names a reference at the walk's position
//! resolves to: each name counts the enclosing scopes that rebind it,
//! and drops out past its initializing write until the walk leaves
//! the top-level statement holding that write.

use std::collections::HashMap;
use std::ops::Range;

use crate::ast::free_vars_hoisted_names::hoist_var_names;
use crate::ast::{Stmt, stmts_flat};

pub(super) struct Scope<'a> {
    names: &'a [String],
    index: HashMap<&'a str, usize>,
    shadow: Vec<u32>,
    written: Vec<bool>,
    written_list: Vec<usize>,
    /// names neither shadowed nor written; the walk skips a subtree at 0
    pub(super) live: usize,
}

/// A scope's bindings of tracked names, to be undone on leaving it.
pub(super) struct Bound(Vec<usize>);

impl<'a> Scope<'a> {
    pub(super) fn new(names: &'a [String]) -> Self {
        let n = names.len();
        Scope {
            names,
            index: names
                .iter()
                .enumerate()
                .map(|(i, s)| (s.as_str(), i))
                .collect(),
            shadow: vec![0; n],
            written: vec![false; n],
            written_list: Vec::new(),
            live: n,
        }
    }

    pub(super) fn name_of(&self, i: usize) -> &str {
        &self.names[i]
    }

    pub(super) fn resolve(&self, n: &str) -> Option<usize> {
        self.index
            .get(n)
            .copied()
            .filter(|&i| self.shadow[i] == 0 && !self.written[i])
    }

    pub(super) fn bind<'n>(&mut self, names: impl IntoIterator<Item = &'n str>) -> Bound {
        let mut bound = Vec::new();
        for n in names {
            if let Some(&i) = self.index.get(n) {
                if self.shadow[i] == 0 && !self.written[i] {
                    self.live -= 1;
                }
                self.shadow[i] += 1;
                bound.push(i);
            }
        }
        Bound(bound)
    }

    /// The declarations a list makes in its own scope (a `var`
    /// anywhere in it, a let / function / class at its top), the
    /// statements at `skip` left out.
    pub(super) fn bind_list(&mut self, l: &[Stmt], skip: Range<usize>) -> Bound {
        let mut names = Vec::new();
        for part in [&l[..skip.start], &l[skip.end..]] {
            hoist_var_names(part, &mut names);
            for s in stmts_flat(part) {
                if let Stmt::LetDecl { name, .. }
                | Stmt::FnDecl { name, .. }
                | Stmt::ClassDecl { name, .. } = s
                {
                    names.push(name.clone());
                }
            }
        }
        self.bind(names.iter().map(String::as_str))
    }

    pub(super) fn unbind(&mut self, Bound(bound): Bound) {
        for i in bound {
            self.shadow[i] -= 1;
            if self.shadow[i] == 0 && !self.written[i] {
                self.live += 1;
            }
        }
    }

    pub(super) fn write(&mut self, i: usize) {
        if !self.written[i] {
            self.written[i] = true;
            self.written_list.push(i);
            if self.shadow[i] == 0 {
                self.live -= 1;
            }
        }
    }

    pub(super) fn unwrite(&mut self) {
        for i in std::mem::take(&mut self.written_list) {
            self.written[i] = false;
            if self.shadow[i] == 0 {
                self.live += 1;
            }
        }
    }
}

/// §14.7.4.2 — a `for` head's declaration scopes the test, the step
/// and the body.
pub(super) fn for_head_names<'s>(init: &'s Stmt, out: &mut Vec<&'s str>) {
    match init {
        Stmt::LetDecl { name, .. } => out.push(name),
        Stmt::Block(list) | Stmt::Multi(list) => list.iter().for_each(|s| for_head_names(s, out)),
        _ => {}
    }
}

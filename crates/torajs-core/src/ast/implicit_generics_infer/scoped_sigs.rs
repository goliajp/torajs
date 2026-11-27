//! The published returns a body's call sniff reads, scope by scope.
//!
//! The call arm answers `h()` with the return the top-level `h`
//! published, looked up by name. A body that binds `h` itself calls
//! that binding wherever the binding's scope reaches, so both walks over
//! the body read the table through a view in which such a name answers
//! the return its own binding's annotation spells, or nothing when that
//! annotation names no function: a parameter, a capture, a `var` or a
//! nested declaration for the whole body, a lexical declaration until
//! the statement list holding it ends. A capture answers off the seed
//! the caller gave for it, which is the construction site's snapshot.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use crate::ast::type_ann::{fnsig, marker};
use crate::ast::{Param, Stmt};

type Bound = Vec<(String, Option<String>)>;

pub(super) struct ScopedSigs<'a> {
    base: &'a HashMap<String, String>,
    /// bindings whose scope is the whole body
    body: Bound,
    /// lexical bindings, the innermost list's last
    lexical: Bound,
    /// where each entered list's lexical bindings start
    marks: Vec<usize>,
    /// `base` with the bindings above applied; `None` while there are none
    view: Option<HashMap<String, String>>,
    /// every published name a binding of the body took over
    shadowed: HashSet<String>,
}

impl<'a> ScopedSigs<'a> {
    /// The view at the body's entry: `params` and the captures their
    /// `__env(..)` lists, a capture typed by `seeds`.
    pub(super) fn new(
        base: &'a HashMap<String, String>,
        params: &[Param],
        seeds: &HashMap<String, String>,
    ) -> Self {
        let mut s = ScopedSigs {
            base,
            body: Vec::new(),
            lexical: Vec::new(),
            marks: Vec::new(),
            view: None,
            shadowed: HashSet::new(),
        };
        if base.is_empty() {
            return s;
        }
        for p in params {
            match p.type_ann.as_deref().and_then(marker::env_caps) {
                Some(caps) => caps.split('|').for_each(|c| s.note(c, seeds.get(c), false)),
                None => s.note(&p.name, p.type_ann.as_ref(), false),
            }
        }
        s
    }

    pub(super) fn view(&self) -> &HashMap<String, String> {
        self.view.as_ref().unwrap_or(self.base)
    }

    pub(super) fn shadowed(&self) -> &HashSet<String> {
        &self.shadowed
    }

    pub(super) fn enter(&mut self) {
        self.marks.push(self.lexical.len());
    }

    pub(super) fn leave(&mut self) {
        let start = self.marks.pop().unwrap_or(0);
        if self.lexical.len() > start {
            self.lexical.truncate(start);
            self.rebuild();
        }
    }

    /// The binding `s` declares in the list being walked, typed by
    /// `binds` as the walk has registered it.
    pub(super) fn declare(&mut self, s: &Stmt, binds: &HashMap<String, String>) {
        match s {
            Stmt::LetDecl { name, is_var, .. } => self.note(name, binds.get(name), !is_var),
            Stmt::UsingDecl { name, .. } => self.note(name, binds.get(name), true),
            Stmt::FnDecl { name, .. } | Stmt::ClassDecl { name, .. } => {
                self.note(name, None, false)
            }
            _ => {}
        }
    }

    /// A lexical binding no statement of the list declares: a loop
    /// variable, a `catch` parameter.
    pub(super) fn bind(&mut self, name: &str, binds: &HashMap<String, String>) {
        self.note(name, binds.get(name), true);
    }

    fn note(&mut self, name: &str, ann: Option<&String>, lexical: bool) {
        if !self.base.contains_key(name) {
            return;
        }
        let ret = ann.and_then(|a| fnsig::call_ret(a)).map(str::to_string);
        self.shadowed.insert(name.to_string());
        let to = if lexical {
            &mut self.lexical
        } else {
            &mut self.body
        };
        to.push((name.to_string(), ret));
        self.rebuild();
    }

    fn rebuild(&mut self) {
        if self.body.is_empty() && self.lexical.is_empty() {
            self.view = None;
            return;
        }
        let mut view = self.base.clone();
        for (name, ret) in self.body.iter().chain(&self.lexical) {
            match ret {
                Some(r) => view.insert(name.clone(), r.clone()),
                None => view.remove(name),
            };
        }
        self.view = Some(view);
    }
}

/// `base` without `names`; borrowed when there are none.
pub(super) fn without<'a>(
    base: &'a HashMap<String, String>,
    names: &HashSet<String>,
) -> Cow<'a, HashMap<String, String>> {
    if names.is_empty() {
        return Cow::Borrowed(base);
    }
    let mut sigs = base.clone();
    sigs.retain(|n, _| !names.contains(n));
    Cow::Owned(sigs)
}

#[cfg(test)]
mod tests;

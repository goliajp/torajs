//! Whether a call through `any` can reach a static method.
//!
//! `C.s(x)` is a typed call (after pass 3 a direct `__sm_C__s(x)`), so
//! a static twin minted only for the slots `s` declares serves a call
//! that hands its arguments over unchecked, and such a call needs the
//! method as a value: the class object read as one (`const k: any = C`,
//! `f(C)`, `C[k]`, a static `this`, which pass 2 spells `C`, a
//! subclass's object, which inherits `s`, an assignment onto the class
//! object, whose function may read `C` as its `this`), or the method
//! itself read without being called there (`C.s.call(..)`,
//! `(C.s as any)(..)`) or called with a spread, which goes through the
//! runtime spread lane. A `constructor` read reaches every class
//! object, and so does code the program builds at run time (`eval`,
//! `Function`). One pass over the arena answers every class.

use std::collections::HashSet;

use crate::ast::{Ast, Expr, PropKey, literal_prop_key};
use crate::ssa::id_hash::HashSet as IdSet;

#[derive(PartialEq, Debug, Clone, Default)]
pub(crate) struct StaticReach {
    /// every class object may be read as a value
    all: bool,
    /// the classes whose object may be read as a value
    classes: HashSet<String>,
    /// the static members read as a value, by declaring-or-inheriting class
    members: HashSet<(String, PropKey)>,
}

impl StaticReach {
    pub(crate) fn new(ast: &Ast) -> Self {
        Self::new_except(ast, |_| false)
    }

    /// [`Self::new`] over the nodes `skip` leaves.
    fn new_except(ast: &Ast, skip: impl Fn(usize) -> bool) -> Self {
        // per node: the object of a member read, a callee, a callee
        // called with a spread, an assignment target
        const OBJ: u8 = 1;
        const CALLEE: u8 = 2;
        const SPREAD: u8 = 4;
        const TARGET: u8 = 8;
        let mut role = vec![0u8; ast.exprs.len()];
        for e in &ast.exprs {
            match e {
                Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => {
                    role[obj.0 as usize] |= OBJ
                }
                Expr::Call { callee, args } | Expr::OptCall { callee, args } => {
                    let spread = args
                        .iter()
                        .any(|a| matches!(ast.get_expr(*a), Expr::Spread { .. }));
                    role[callee.0 as usize] |= if spread { CALLEE | SPREAD } else { CALLEE };
                }
                Expr::Assign { target, .. } => role[target.0 as usize] |= TARGET,
                _ => {}
            }
        }
        let classes: IdSet<&str> = ast.class_parents.keys().map(String::as_str).collect();
        let mut out = StaticReach::default();
        for (i, e) in ast.exprs.iter().enumerate() {
            if skip(i) {
                continue;
            }
            let r = role[i];
            match e {
                Expr::Ident(n) if r & OBJ == 0 => {
                    out.all |= crate::ast::dynamic_code::names_code_global(n);
                    out.all |= r & CALLEE == 0 && n.starts_with("__sm_");
                    if classes.contains(n.as_str()) {
                        out.class(ast, n);
                    }
                }
                Expr::Member { obj, name } | Expr::OptChain { obj, name } => {
                    out.all |= name == "constructor";
                    if classes.contains(name.as_str()) {
                        out.class(ast, name);
                    }
                    let Expr::Ident(c) = ast.get_expr(*obj) else {
                        continue;
                    };
                    if !classes.contains(c.as_str()) {
                        continue;
                    }
                    if r & TARGET != 0 {
                        out.class(ast, c);
                    } else if r & CALLEE == 0 || r & SPREAD != 0 {
                        let key = PropKey::from(name.as_str());
                        for a in ancestors(ast, c) {
                            out.members.insert((a.to_string(), key.clone()));
                        }
                    }
                }
                Expr::Index { index, .. } | Expr::OptIndex { index, .. } => {
                    if let Some(k) = literal_prop_key(ast, *index)
                        && let Some(c) = k.as_str().filter(|c| classes.contains(c))
                    {
                        out.class(ast, c);
                    }
                }
                _ => {}
            }
        }
        out.all |= ast.compiles_strings;
        out
    }

    /// Record the object of class `c` as read: its statics and those it
    /// inherits.
    fn class(&mut self, ast: &Ast, c: &str) {
        for a in ancestors(ast, c) {
            self.classes.insert(a.to_string());
        }
    }

    /// May the object of class `class`, or a static member it declares
    /// or inherits, be read as a value?
    pub(crate) fn object_or_member_read(&self, class: &str) -> bool {
        self.all || self.classes.contains(class) || self.members.iter().any(|(c, _)| c == class)
    }

    /// May a call through `any` reach static `key` of class `class`?
    pub(crate) fn reaches(&self, class: &str, key: &PropKey) -> bool {
        self.all
            || self.classes.contains(class)
            || (self.members).contains(&(class.to_string(), key.clone()))
    }
}

impl Ast {
    /// [`StaticReach`] over the arena as it stands, which a pass after
    /// the desugar may have grown, leaving out the nodes `skip` names:
    /// a node a rewrite left behind, and the class prologue, which
    /// installs every static on its class object.
    pub(crate) fn static_reach_now(&self, skip: impl Fn(usize) -> bool) -> StaticReach {
        StaticReach::new_except(self, skip)
    }
}

/// `c` and the classes it extends, nearest first.
fn ancestors<'a>(ast: &'a Ast, c: &'a str) -> impl Iterator<Item = &'a str> {
    let mut next = Some(c);
    // the hop bound guards a malformed `extends` cycle
    std::iter::from_fn(move || {
        let cur = next?;
        next = ast.class_parents.get(cur).and_then(|p| p.as_deref());
        Some(cur)
    })
    .take(ast.class_parents.len() + 1)
}

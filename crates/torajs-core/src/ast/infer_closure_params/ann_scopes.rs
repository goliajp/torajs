//! The receiver table read at one site: the annotations of the
//! bindings visible there, scope by scope (§9.1 Environment Records).
//!
//! The flat table is keyed by bare name, so two functions that each
//! declare an `fs` of a different type share one entry, and the arrows
//! one of them pushes are typed from the other's element type: the
//! checker then refuses a program bun runs (`fs: Array<() => number>`
//! in one function, `fs: Array<() => string>` in the next). Such a
//! program reads each name through the scopes enclosing the site
//! instead: the block, the loop head, the catch clause, the function
//! (its parameters and hoisted `var`s), and for a lifted arrow the
//! scope the arrow was written in, up to the module. A declaration
//! without an annotation shadows like any other and answers what its
//! initializer gives it, the way the module's own bindings are read:
//! a literal, `new Map<K, V>()`, or a call to a function that declares
//! its return; any other initializer answers nothing.
//!
//! The walk is paid only by a program in which some name is declared
//! twice with different annotations, and there only once a site asks;
//! everywhere else the flat table already gives every site the answer
//! the scopes would. A site the walk does not reach reads the module's
//! scope.

use super::super::{Ast, ExprId};
use awaited::{Await, Awaited};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use walk::walk;

mod awaited;
mod collisions;
mod walk;
pub(in crate::ast) use collisions::{Collisions, module_and_scopes};

/// The module's scope, the first one the walk makes.
const ROOT: u32 = 0;

pub(in crate::ast) struct AnnScopes {
    flat: HashMap<String, String>,
    /// Set when some name collides: the walk, made when the first site
    /// asks. The AST is not changed between the table and its last
    /// reader, so a walk made then answers as one made up front.
    scoped: Option<Pending>,
    /// The bindings an `await` initializes, when the program has any
    awaited: Option<Awaited>,
    /// [`Anns::may_hold_box`]'s names, made when the first site asks
    boxes: OnceCell<HashSet<String>>,
}

struct Pending {
    declared_rets: HashMap<String, String>,
    walked: OnceCell<Walked>,
}

struct Walked {
    scopes: Vec<Scope>,
    site: HashMap<ExprId, u32>,
    awaits: Vec<Await>,
}

struct Scope {
    parent: Option<u32>,
    names: HashMap<String, Option<String>>,
}

/// The bindings one site sees.
#[derive(Clone, Copy)]
pub(in crate::ast) struct Anns<'a> {
    flat: &'a HashMap<String, String>,
    walked: Option<&'a Walked>,
    scope: Option<u32>,
    awaited: Option<&'a Awaited>,
    boxes: &'a OnceCell<HashSet<String>>,
}

impl<'a> Anns<'a> {
    /// A site the walk did not reach reads the module's bindings; a
    /// name no enclosing scope declares is not bound there, whatever
    /// another function calls the same name. An unannotated binding an
    /// `await` initializes answers what [`awaited`] proved for it.
    pub(in crate::ast) fn get(&self, name: &str) -> Option<&'a String> {
        let Some(w) = self.walked else {
            let awaited = || self.awaited?.flat_get(self.scope, name);
            return self.flat.get(name).or_else(awaited);
        };
        let mut s = Some(self.scope.unwrap_or(ROOT));
        while let Some(i) = s {
            let sc = &w.scopes[i as usize];
            if let Some(ann) = sc.names.get(name) {
                return ann.as_ref().or_else(|| self.awaited?.answer(i, name));
            }
            s = sc.parent;
        }
        None
    }

    /// What [`awaited`] proved for `name`, when the binding the site
    /// sees by that name is one an `await` initializes.
    pub(in crate::ast) fn awaited(&self, name: &str) -> Option<&'a String> {
        let aw = self.awaited?;
        let Some(w) = self.walked else {
            return (!self.flat.contains_key(name))
                .then(|| aw.flat_get(self.scope, name))
                .flatten();
        };
        let mut s = Some(self.scope.unwrap_or(ROOT));
        while let Some(i) = s {
            let sc = &w.scopes[i as usize];
            if let Some(ann) = sc.names.get(name) {
                return ann.is_none().then(|| aw.answer(i, name)).flatten();
            }
            s = sc.parent;
        }
        None
    }

    pub(in crate::ast) fn contains_key(&self, name: &str) -> bool {
        self.get(name).is_some()
    }

    /// Can a binding called `name`, whatever its annotation, hold an
    /// `any` value as it is ([`super::lit_ann::box_holders`])?
    pub(in crate::ast) fn may_hold_box(&self, ast: &Ast, name: &str) -> bool {
        (self.boxes.get_or_init(|| super::lit_ann::box_holders(ast))).contains(name)
    }
}

impl AnnScopes {
    pub(in crate::ast) fn flat(flat: HashMap<String, String>) -> Self {
        AnnScopes {
            flat,
            scoped: None,
            awaited: None,
            boxes: OnceCell::new(),
        }
    }

    /// `declared_rets` feeds the initializer inference of the
    /// unannotated bindings, the one the flat table applies to the
    /// module's.
    pub(in crate::ast) fn scoped(
        flat: HashMap<String, String>,
        declared_rets: HashMap<String, String>,
    ) -> Self {
        let walked = OnceCell::new();
        let scoped = Some(Pending {
            declared_rets,
            walked,
        });
        AnnScopes {
            flat,
            scoped,
            awaited: None,
            boxes: OnceCell::new(),
        }
    }

    /// The bindings `site` of `ast` sees.
    pub(in crate::ast) fn at(&self, ast: &Ast, site: ExprId) -> Anns<'_> {
        let walked =
            (self.scoped.as_ref()).map(|p| p.walked.get_or_init(|| walk(ast, &p.declared_rets)));
        let awaited = self.awaited.as_ref();
        // a flat table's await answers are read through a walk of their own
        let sites = walked.or(awaited.and_then(|a| a.walked.as_ref()));
        Anns {
            flat: &self.flat,
            walked,
            scope: sites.and_then(|w| w.site.get(&site).copied()),
            awaited,
            boxes: &self.boxes,
        }
    }
}

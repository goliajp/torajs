//! The slots and their classes: a union-find over declarations, where
//! each class also keeps the slots of the function types inside it
//! (what a call through it returns, what it hands its i-th parameter)
//! so that two classes merged merge those too.

use crate::ast::ExprId;
use std::collections::{BTreeSet, HashMap};

/// One declaration that can hold a function value.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(super) enum Slot {
    /// a let / const / var; the top level is the function `""`
    Let {
        f: String,
        name: String,
        init: ExprId,
    },
    Param {
        f: String,
        i: usize,
    },
    Ret {
        f: String,
    },
    /// a for-of binding, keyed by its element read
    Bind {
        f: String,
        name: String,
        at: ExprId,
    },
}

/// A function type inside a slot's function type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Proj {
    Ret,
    Param(usize),
}

/// What reached a class.
#[derive(Default, Clone, Debug)]
pub(super) struct Facts {
    /// a function value, or a function-typed annotation
    pub(super) fnish: bool,
    /// a value known to be a closure cell
    pub(super) cell: bool,
    /// a value of unknown shape
    pub(super) unknown: bool,
    /// the sinks that take only cells, by reason
    pub(super) sinks: BTreeSet<&'static str>,
    /// the functions (declared or lifted) whose values reached it
    pub(super) fns: BTreeSet<String>,
}

impl Facts {
    fn absorb(&mut self, o: Facts) {
        self.fnish |= o.fnish;
        self.cell |= o.cell;
        self.unknown |= o.unknown;
        self.sinks.extend(o.sinks);
        self.fns.extend(o.fns);
    }

    /// `C` closure cell, `U` unknown, `F` bare code address.
    pub(super) fn answer(&self) -> char {
        if self.cell || !self.sinks.is_empty() {
            'C'
        } else if self.unknown {
            'U'
        } else {
            'F'
        }
    }
}

#[derive(Default)]
pub(super) struct Graph {
    ids: HashMap<Slot, u32>,
    pub(super) keys: Vec<Option<Slot>>,
    parent: Vec<u32>,
    facts: Vec<Facts>,
    projs: Vec<HashMap<Proj, u32>>,
}

impl Graph {
    fn node(&mut self, key: Option<Slot>) -> u32 {
        let id = self.parent.len() as u32;
        self.parent.push(id);
        self.keys.push(key);
        self.facts.push(Facts::default());
        self.projs.push(HashMap::new());
        id
    }

    pub(super) fn slot(&mut self, s: &Slot) -> u32 {
        if let Some(&id) = self.ids.get(s) {
            return id;
        }
        let id = self.node(Some(s.clone()));
        self.ids.insert(s.clone(), id);
        id
    }

    pub(super) fn find(&mut self, mut a: u32) -> u32 {
        while self.parent[a as usize] != a {
            let up = self.parent[self.parent[a as usize] as usize];
            self.parent[a as usize] = up;
            a = up;
        }
        a
    }

    /// The slot of the function type `p` inside `a`'s.
    pub(super) fn proj(&mut self, a: u32, p: Proj) -> u32 {
        let r = self.find(a);
        if let Some(&id) = self.projs[r as usize].get(&p) {
            return id;
        }
        let id = self.node(None);
        self.projs[r as usize].insert(p, id);
        id
    }

    pub(super) fn union(&mut self, a: u32, b: u32) {
        let mut work = vec![(a, b)];
        while let Some((a, b)) = work.pop() {
            let (ra, rb) = (self.find(a), self.find(b));
            if ra == rb {
                continue;
            }
            self.parent[rb as usize] = ra;
            let fb = std::mem::take(&mut self.facts[rb as usize]);
            self.facts[ra as usize].absorb(fb);
            let pb = std::mem::take(&mut self.projs[rb as usize]);
            for (p, nb) in pb {
                match self.projs[ra as usize].get(&p) {
                    Some(&na) => work.push((na, nb)),
                    None => {
                        self.projs[ra as usize].insert(p, nb);
                    }
                }
            }
        }
    }

    pub(super) fn len(&self) -> u32 {
        self.parent.len() as u32
    }

    pub(super) fn facts(&mut self, a: u32) -> &mut Facts {
        let r = self.find(a);
        &mut self.facts[r as usize]
    }
}

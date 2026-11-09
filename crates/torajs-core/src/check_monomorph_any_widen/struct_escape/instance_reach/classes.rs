//! Which classes a value of a type may hold an instance of.
//!
//! An instance of `C` is reachable from a value typed `T` when `T`
//! names `C`, or names a class whose fields or method signatures do,
//! or a class on the same `extends` chain: a value typed `D` may be
//! a subclass, and a call through `any` on it reaches every method
//! along the chain. A class whose fields are not known here (a
//! generic class, a class expression) may hold anything.

use std::collections::HashMap;

use crate::ast::Ast;
use crate::check::{Checker, Type};

/// A set of classes, one bit per class of [`Classes`].
#[derive(Clone, PartialEq)]
pub(super) struct Bits(Vec<u64>);

impl Bits {
    pub(super) fn empty(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }

    fn full(n: usize) -> Bits {
        let mut b = Bits(vec![!0; n.div_ceil(64)]);
        if let Some(last) = b.0.last_mut()
            && !n.is_multiple_of(64)
        {
            *last = (1 << (n % 64)) - 1;
        }
        b
    }

    pub(super) fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }

    pub(super) fn get(&self, i: usize) -> bool {
        self.0[i / 64] & (1 << (i % 64)) != 0
    }

    pub(super) fn union(&mut self, o: &Bits) {
        self.0.iter_mut().zip(&o.0).for_each(|(a, b)| *a |= b);
    }

    pub(super) fn meet(&mut self, o: &Bits) {
        self.0.iter_mut().zip(&o.0).for_each(|(a, b)| *a &= b);
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.iter().all(|w| *w == 0)
    }

    pub(super) fn within(&self, o: &Bits) -> bool {
        self.0.iter().zip(&o.0).all(|(a, b)| a & !b == 0)
    }

    /// The classes in the set, in order.
    fn ones(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(w, &x)| {
            std::iter::successors((x != 0).then_some(x), |&y| {
                Some(y & (y - 1)).filter(|&z| z != 0)
            })
            .map(move |y| w * 64 + y.trailing_zeros() as usize)
        })
    }
}

/// Every declared class, with the classes its instances may hold.
pub(super) struct Classes<'a> {
    pub(super) index: HashMap<&'a str, usize>,
    pub(super) names: Vec<&'a str>,
    /// classes whose field struct is known, by field count
    by_len: HashMap<usize, Vec<usize>>,
    edges: Vec<Bits>,
    /// a class whose fields are unknown holds anything
    open: Vec<bool>,
    memo: Vec<Option<Bits>>,
}

impl<'a> Classes<'a> {
    pub(super) fn new(c: &'a Checker, ast: &'a Ast) -> Self {
        let mut names: Vec<&str> = ast.class_parents.keys().map(String::as_str).collect();
        names.sort_unstable();
        let n = names.len();
        let index: HashMap<&str, usize> = names.iter().enumerate().map(|(i, s)| (*s, i)).collect();
        let mut this = Classes {
            index,
            names,
            by_len: HashMap::new(),
            edges: vec![Bits::empty(n); n],
            open: vec![false; n],
            memo: vec![None; n],
        };
        for i in 0..n {
            let name = this.names[i];
            match c.class_structs.get(name) {
                Some(Type::Struct(fs)) => {
                    this.by_len.entry(fs.len()).or_default().push(i);
                    let mut e = Bits::empty(n);
                    fs.iter().for_each(|(_, t)| this.mention(t, &mut e));
                    this.edges[i].union(&e);
                }
                _ => this.open[i] = true,
            }
            if let Some(Some(p)) = ast.class_parents.get(name)
                && let Some(&j) = this.index.get(p.as_str())
            {
                this.edges[i].set(j);
                this.edges[j].set(i);
            }
        }
        // a method's signature: `__cm_<C>__<key>`
        for (g, t) in &c.globals {
            let Some(rest) = g.strip_prefix("__cm_") else {
                continue;
            };
            for (at, _) in rest.match_indices("__") {
                if let Some(&i) = this.index.get(&rest[..at]) {
                    let mut e = Bits::empty(n);
                    this.mention(t, &mut e);
                    this.edges[i].union(&e);
                }
            }
        }
        this
    }

    pub(super) fn none(&self) -> Bits {
        Bits::empty(self.names.len())
    }

    pub(super) fn all(&self) -> Bits {
        Bits::full(self.names.len())
    }

    /// The classes type `t` names directly.
    pub(super) fn mention(&self, t: &Type, out: &mut Bits) {
        match t {
            Type::ClassRef(name) => self.mention_name(name, out),
            Type::Struct(fs) => fs.iter().for_each(|(_, t)| self.mention(t, out)),
            Type::Array(t)
            | Type::Nullable(t, _)
            | Type::Promise(t)
            | Type::MapIter(t)
            | Type::Rest(t) => self.mention(t, out),
            Type::Map(k, v) | Type::Dict(k, v) => {
                self.mention(k, out);
                self.mention(v, out);
            }
            Type::Union(ts) => ts.iter().for_each(|t| self.mention(t, out)),
            Type::Function(ps, r) => {
                ps.iter().for_each(|t| self.mention(t, out));
                self.mention(r, out);
            }
            _ => {}
        }
    }

    /// A class reference, possibly to a generic instance (`Box<C>`).
    fn mention_name(&self, name: &str, out: &mut Bits) {
        if let Some(&i) = self.index.get(name) {
            return out.set(i);
        }
        let base = name.split('<').next().unwrap_or(name);
        let Some(&i) = self.index.get(base) else {
            return out.union(&self.all());
        };
        out.set(i);
        let ident = |ch: char| !(ch.is_alphanumeric() || ch == '_' || ch == '$');
        for tok in name[base.len()..].split(ident) {
            if let Some(&j) = self.index.get(tok) {
                out.set(j);
            }
        }
    }

    /// The classes whose field struct is `t`: a value typed by the
    /// struct of a class may be one of its instances.
    pub(super) fn struct_owners(&self, c: &Checker, t: &Type, out: &mut Bits) {
        let Type::Struct(fs) = t else {
            return;
        };
        for &i in self.by_len.get(&fs.len()).into_iter().flatten() {
            if c.class_structs.get(self.names[i]) == Some(t) {
                out.set(i);
            }
        }
    }

    /// `bits` with every class an instance of one of them may hold.
    pub(super) fn close(&mut self, bits: &Bits) -> Bits {
        let mut out = self.none();
        for i in bits.ones() {
            out.union(self.reach(i));
        }
        out
    }

    /// Everything an instance of class `i` may hold; `i` itself only
    /// through a cycle.
    pub(super) fn contents(&mut self, i: usize) -> Bits {
        if self.open[i] {
            return self.all();
        }
        let e = self.edges[i].clone();
        self.close(&e)
    }

    fn reach(&mut self, i: usize) -> &Bits {
        if self.memo[i].is_some() {
            return self.memo[i].as_ref().unwrap();
        }
        let n = self.names.len();
        let mut seen = Bits::empty(n);
        let mut stack = vec![i];
        seen.set(i);
        while let Some(j) = stack.pop() {
            if self.open[j] {
                seen = self.all();
                break;
            }
            for k in 0..n {
                if self.edges[j].get(k) && !seen.get(k) {
                    seen.set(k);
                    stack.push(k);
                }
            }
        }
        self.memo[i].insert(seen)
    }
}

//! The classes an instance of a held tree crosses into.

use std::collections::{HashMap, HashSet};

use super::super::value_places::{Into, Place, into};
use super::base;
use crate::ast::{Ast, ExprId};
use crate::ast_throw_info::obj_cast::field_ann;
use crate::ast_throw_info::{elem_ann, unalias};
use crate::check::Type;
use crate::check_type_ann::{split_top_pipe, strip_nullable};

/// The classes outside `tree` a value typed with a class of `tree`, or
/// holding one in an array's elements, an object's fields or a map's
/// values at any depth, is handed to a place of: a binding, a return or
/// a slot annotated or typed with that class in the same position
/// (`const ns: N[] = ps` hands each `P` of `ps` to the `N` slots `ns`
/// reads, `const hn: { p: N } = hp` the `P` of `hp.p` to `hn.p`).
pub(super) fn crossed_into(
    ast: &Ast,
    types: &HashMap<ExprId, Type>,
    places: &HashMap<ExprId, Place>,
    tree: &HashSet<String>,
) -> HashSet<String> {
    let mut out = Crossed {
        ast,
        tree,
        classes: HashSet::new(),
    };
    for e in (0..ast.exprs.len()).map(|i| ExprId(i as u32)) {
        let Some(t) = types.get(&e).filter(|t| in_tree(t, tree)) else {
            continue;
        };
        match places.get(&e) {
            Some(Place::Bind(Some(a)) | Place::Ret(Some(a))) => out.by_ann(t, a),
            Some(Place::Expr(p)) => match into(ast, types, *p, e) {
                Into::Ann(a) => out.by_ann(t, a),
                Into::Slot(Some(s)) => out.by_type(t, s),
                _ => {}
            },
            _ => {}
        }
    }
    out.classes
}

/// Whether `t` is a class of `tree`, or holds one under nullables,
/// arrays, object fields and map values.
fn in_tree(t: &Type, tree: &HashSet<String>) -> bool {
    match t {
        Type::ClassRef(c) => tree.contains(base(c)),
        Type::Nullable(t) | Type::Array(t) | Type::Map(_, t) => in_tree(t, tree),
        Type::Struct(fs) => fs.iter().any(|(_, t)| in_tree(t, tree)),
        _ => false,
    }
}

struct Crossed<'a> {
    ast: &'a Ast,
    tree: &'a HashSet<String>,
    classes: HashSet<String>,
}

impl Crossed<'_> {
    /// Note the class outside the tree that `c` spells, when `t` is a
    /// class of the tree.
    fn class(&mut self, t: &str, c: &str) {
        let c = base(strip_nullable(c).trim());
        if self.tree.contains(base(t))
            && self.ast.class_parents.contains_key(c)
            && !self.tree.contains(c)
        {
            self.classes.insert(c.to_string());
        }
    }

    /// The classes a value typed `t` crosses into in a slot the
    /// annotation `a` spells, position by position.
    fn by_ann(&mut self, t: &Type, a: &str) {
        match t {
            Type::ClassRef(c) => self.class(c, a),
            Type::Nullable(t) => self.by_ann(t, a),
            Type::Array(e) => {
                if let Some(ea) = elem_ann(self.ast, a) {
                    self.by_ann(e, &ea);
                }
            }
            Type::Map(_, v) => {
                if let Some(va) = map_value_ann(self.ast, a) {
                    self.by_ann(v, &va);
                }
            }
            Type::Struct(fs) => {
                let owner = unalias(self.ast, a);
                for (k, ft) in fs.iter() {
                    if let Some(fa) = field_ann(self.ast, owner, &k.lossy()) {
                        self.by_ann(ft, &fa);
                    }
                }
            }
            _ => {}
        }
    }

    /// [`Self::by_ann`] for a slot typed `s`.
    fn by_type(&mut self, t: &Type, s: &Type) {
        match (t, s) {
            (Type::ClassRef(c), Type::ClassRef(d)) => self.class(c, d),
            (Type::Nullable(t), s) => self.by_type(t, s),
            (t, Type::Nullable(s)) => self.by_type(t, s),
            (Type::Array(t), Type::Array(s)) | (Type::Map(_, t), Type::Map(_, s)) => {
                self.by_type(t, s)
            }
            (Type::Struct(tf), Type::Struct(sf)) => {
                for (k, ft) in tf.iter() {
                    if let Some((_, st)) = sf.iter().find(|(n, _)| n == k) {
                        self.by_type(ft, st);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The value annotation of the map annotation `a` (`Map<K, V>`, or a
/// type alias of one).
fn map_value_ann(ast: &Ast, a: &str) -> Option<String> {
    let args = unalias(ast, a).strip_prefix("Map<")?.strip_suffix('>')?;
    match split_top_pipe(args).as_slice() {
        [_, v] => Some(v.trim().to_string()),
        _ => None,
    }
}

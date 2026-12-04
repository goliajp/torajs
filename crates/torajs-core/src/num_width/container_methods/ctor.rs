//! The entries a `Map` / `Set` / `WeakMap` / `WeakSet` constructor is
//! handed (§24.1.1.1, §24.2.2.1, §24.3.1.1, §24.4.1.1) are added to the
//! new container one by one, so the constructor is a write point of
//! the element class (and of a Map's key point `__key`) exactly as
//! `add` / `set` are: scalar widths flow in one way, containers alias
//! through the nested edge.

use super::super::magnitude::f64_flow;
use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::{Expr, ExprId};
use crate::check::Type;

/// What each item an iterable yields is, as far as width goes.
enum Items {
    /// No items: no argument, `undefined`, `null`.
    None,
    /// Values of this class.
    Of(SlotKeyId),
    /// `[k, v]` arrays; `None` on a side is an integer index.
    Pairs(Option<SlotKeyId>, Option<SlotKeyId>),
    /// Integer indices (`a.keys()`).
    Indices,
    /// Not numbers (a string's code points).
    NonNumber,
    /// A source the walk does not follow: anything may come out.
    Opaque,
}

impl Analysis<'_> {
    /// Wire the entries `args` hand a `new class(...)` into `dst`.
    pub(in crate::num_width) fn ctor_entries(
        &mut self,
        dst: SlotKeyId,
        class: &str,
        args: &[ExprId],
        scope: &Scope,
    ) {
        let ek = self.keys.elem(dst);
        if !matches!(class, "Map" | "WeakMap") {
            match self.iterable_items(args.first().copied(), scope) {
                Items::Of(k) => self.elem_edge(k, ek),
                Items::Opaque => self.add_container_constraint(ek, f64_flow()),
                Items::None | Items::Pairs(..) | Items::Indices | Items::NonNumber => {}
            }
            return;
        }
        let kk = self.keys.field(dst, "__key");
        self.mark_containerish(kk);
        let ast = self.ast;
        if let Some(&a0) = args.first()
            && let Expr::Array(els) = ast.get_expr(a0)
        {
            for &el in els {
                self.ctor_pair(el, ek, kk, scope);
            }
            return;
        }
        let items = self.iterable_items(args.first().copied(), scope);
        self.pair_items(items, ek, kk);
    }

    /// One element of a Map constructor's array literal: a `[k, v]`
    /// literal writes v to the elements and k to the keys the way
    /// `m.set(k, v)` does; any other element is a pair whose two sides
    /// the walk cannot tell apart.
    fn ctor_pair(&mut self, el: ExprId, ek: SlotKeyId, kk: SlotKeyId, scope: &Scope) {
        let ast = self.ast;
        match ast.get_expr(el) {
            Expr::Array(pair) if !pair.iter().any(|p| self.is_spread(*p)) => {
                for (side, dst) in [(pair.first(), kk), (pair.get(1), ek)] {
                    match side {
                        Some(&e) => {
                            let w = self.flow(e, scope);
                            self.add_container_constraint(dst, w);
                            self.fn_value_flow(dst, e, scope);
                            if let Some(ck) = self.container_key_of(e, scope) {
                                self.nested_unions.push((dst, ck));
                            }
                        }
                        // a missing side reads as undefined
                        None => self.add_container_constraint(dst, f64_flow()),
                    }
                }
            }
            Expr::Spread { expr } => {
                let items = self.iterable_items(Some(*expr), scope);
                self.pair_items(items, ek, kk);
            }
            _ => {
                let items = match self.container_key_of(el, scope) {
                    Some(pk) => Items::Of(pk),
                    None => Items::Opaque,
                };
                self.pair_items(items, ek, kk);
            }
        }
    }

    /// Map entries out of `items`: each item is a `[k, v]` pair.
    fn pair_items(&mut self, items: Items, ek: SlotKeyId, kk: SlotKeyId) {
        match items {
            Items::Of(k) => {
                let side = self.keys.elem(k);
                self.elem_edge(side, ek);
                self.width_edge(side, kk);
            }
            Items::Pairs(key, val) => {
                if let Some(k) = key {
                    self.width_edge(k, kk);
                }
                if let Some(v) = val {
                    self.elem_edge(v, ek);
                }
            }
            Items::Opaque => {
                self.add_container_constraint(ek, f64_flow());
                self.add_container_constraint(kk, f64_flow());
            }
            Items::None | Items::Indices | Items::NonNumber => {}
        }
    }

    /// What the items `src` yields are.
    fn iterable_items(&mut self, src: Option<ExprId>, scope: &Scope) -> Items {
        let Some(src) = src else {
            return Items::None;
        };
        let types = self.expr_types;
        match types.get(&src) {
            _ if matches!(self.ast.get_expr(src), Expr::Null) => return Items::None,
            _ if matches!(self.ast.get_expr(src), Expr::Array(_)) => {
                return match self.container_key_of(src, scope) {
                    Some(k) => Items::Of(self.keys.elem(k)),
                    None => Items::Opaque,
                };
            }
            Some(Type::Undefined | Type::Null) => return Items::None,
            Some(Type::String) => return Items::NonNumber,
            // an `any` element is whatever the any side stored
            Some(Type::Array(t)) if **t == Type::Any => return Items::Opaque,
            Some(Type::Array(_) | Type::Set) => {
                if let Some(k) = self.container_key_of(src, scope) {
                    return Items::Of(self.keys.elem(k));
                }
            }
            Some(Type::Map(..)) => {
                if let Some(k) = self.container_key_of(src, scope) {
                    return self.map_pairs(k);
                }
            }
            _ => {}
        }
        self.iterator_items(src, scope).unwrap_or(Items::Opaque)
    }

    /// `x.values()` / `x.keys()` / `x.entries()` on a Map, a Set or an
    /// array the walk follows.
    fn iterator_items(&mut self, src: ExprId, scope: &Scope) -> Option<Items> {
        let ast = self.ast;
        let Expr::Call { callee, args } = ast.get_expr(src) else {
            return None;
        };
        let Expr::Member { obj, name } = ast.get_expr(*callee) else {
            return None;
        };
        if !args.is_empty() {
            return None;
        }
        let (obj, name) = (*obj, name.as_str());
        let types = self.expr_types;
        let ty = types.get(&obj)?;
        if !matches!(ty, Type::Map(..) | Type::Set | Type::Array(_)) {
            return None;
        }
        let rk = self.container_key_of(obj, scope)?;
        let ek = self.keys.elem(rk);
        Some(match (ty, name) {
            (Type::Array(_), "keys") => Items::Indices,
            (Type::Map(..), "keys") => Items::Of(self.keys.field(rk, "__key")),
            (_, "values") | (Type::Set, "keys") => Items::Of(ek),
            (Type::Map(..), "entries") => self.map_pairs(rk),
            (Type::Set, "entries") => Items::Pairs(Some(ek), Some(ek)),
            (Type::Array(_), "entries") => Items::Pairs(None, Some(ek)),
            _ => return None,
        })
    }

    /// A Map's entries as `[key, value]` pairs.
    fn map_pairs(&mut self, mk: SlotKeyId) -> Items {
        let kk = self.keys.field(mk, "__key");
        Items::Pairs(Some(kk), Some(self.keys.elem(mk)))
    }

    /// One-way width edge from `src` to `dst`.
    fn width_edge(&mut self, src: SlotKeyId, dst: SlotKeyId) {
        self.c_edges.entry(src).or_default().push((dst, false));
    }

    /// The element edge: the width one way, and the nested alias for
    /// the items that are containers themselves.
    pub(in crate::num_width) fn elem_edge(&mut self, src: SlotKeyId, ek: SlotKeyId) {
        self.width_edge(src, ek);
        self.nested_unions.push((ek, src));
    }

    fn is_spread(&self, e: ExprId) -> bool {
        matches!(self.ast.get_expr(e), Expr::Spread { .. })
    }

    /// The receiver key of a method called on a fresh `new Map(...)` /
    /// `new Set(...)` no binding holds, with its entries wired.
    pub(in crate::num_width) fn fresh_collection_key(
        &mut self,
        obj: ExprId,
        scope: &Scope,
    ) -> Option<SlotKeyId> {
        let ast = self.ast;
        let Expr::New {
            class_name, args, ..
        } = ast.get_expr(obj)
        else {
            return None;
        };
        if !matches!(class_name.as_str(), "Map" | "WeakMap" | "Set" | "WeakSet") {
            return None;
        }
        let anon = self.keys.anon(obj.0);
        self.mark_containerish(anon);
        self.ctor_entries(anon, class_name, args, scope);
        Some(anon)
    }
}

#[cfg(test)]
#[path = "ctor_tests.rs"]
mod tests;

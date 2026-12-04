//! The result keys of member calls whose product is a fresh container:
//! builtin products (`s.split(sep)`, `Object.keys`, a Set operation)
//! and `flat` / `flatMap`.

use super::super::magnitude::f64_flow;
use super::super::{Analysis, Scope, SlotKeyId};
use crate::ast::Expr;
use crate::ast::ExprId;
use crate::check::Type;

/// The Set methods that answer a new Set (§24.2.4).
fn is_set_op(name: &str) -> bool {
    matches!(
        name,
        "union" | "intersection" | "difference" | "symmetricDifference"
    )
}

impl<'a> Analysis<'a> {
    /// The product point of a builtin that builds a fresh container out
    /// of something that is not one: `s.split(sep)` on a string,
    /// `Object.keys` / `getOwnPropertyNames` / `values`, and a Set
    /// operation (`set_op_elems`). Without a key
    /// nothing joined the product to the bindings that hold it, so a
    /// class reaching an `any` slot left them narrow.
    pub(super) fn fresh_builtin_product_key(
        &mut self,
        eid: ExprId,
        obj: ExprId,
        name: &str,
        args: &[ExprId],
        scope: &Scope,
    ) -> Option<SlotKeyId> {
        if !self.is_fresh_builtin_product(eid, obj, name, args, scope) {
            return None;
        }
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        if is_set_op(name) {
            self.set_op_elems(anon, obj, name, args, scope);
        }
        Some(anon)
    }

    /// §24.2.4 — a Set operation's product holds members of the
    /// receiver and, but for `difference`, of the argument, whose
    /// members it reads through `keys()`: a Set's elements, a Map's
    /// keys. Unwired, the product's elements stay at the integer
    /// default whatever the operands hold.
    fn set_op_elems(
        &mut self,
        anon: SlotKeyId,
        obj: ExprId,
        name: &str,
        args: &[ExprId],
        scope: &Scope,
    ) {
        let aek = self.keys.elem(anon);
        let mut srcs = vec![];
        // a receiver or argument no binding holds (`new Set([…]).union(b)`)
        // is keyed the way a method call on it is
        let recv =
            (self.container_key_of(obj, scope)).or_else(|| self.fresh_collection_key(obj, scope));
        srcs.push(recv.map(|rk| self.keys.elem(rk)));
        if name != "difference"
            && let Some(&a0) = args.first()
        {
            let types = self.expr_types;
            let ak =
                (self.container_key_of(a0, scope)).or_else(|| self.fresh_collection_key(a0, scope));
            srcs.push(match (types.get(&a0), ak) {
                (Some(Type::Set), Some(k)) => Some(self.keys.elem(k)),
                (Some(Type::Map(..)), Some(k)) => Some(self.keys.field(k, "__key")),
                _ => None,
            });
        }
        for src in srcs {
            match src {
                Some(src) => self.elem_edge(src, aek),
                None => self.add_container_constraint(aek, f64_flow()),
            }
        }
    }

    /// The gate of [`Self::fresh_builtin_product_key`], shared with the
    /// read-only lookup so the two sides key the same calls. A user
    /// class owning `split`, or a separator that may carry
    /// `Symbol.split`, answers its own array, which is no fresh product.
    pub(in crate::num_width) fn is_fresh_builtin_product(
        &self,
        eid: ExprId,
        obj: ExprId,
        name: &str,
        args: &[ExprId],
        scope: &Scope,
    ) -> bool {
        match self.ast.get_expr(obj) {
            Expr::Ident(ns) if ns == "Object" && self.resolve(ns, scope).is_none() => {
                matches!(name, "keys" | "getOwnPropertyNames" | "values")
            }
            _ if is_set_op(name) => {
                (!self.any_class_owns_method(name) || self.demoted.contains_key(&eid))
                    && matches!(self.expr_types.get(&obj), Some(Type::Set))
            }
            _ => {
                name == "split"
                    && (!self.any_class_owns_method("split") || self.demoted.contains_key(&eid))
                    && self.is_string_typed(obj)
                    && args.first().is_none_or(|a| self.is_string_typed(*a))
            }
        }
    }

    /// Whether the checker types `e` as a string, a literal one included.
    fn is_string_typed(&self, e: ExprId) -> bool {
        match self.expr_types.get(&e) {
            Some(Type::String) => true,
            Some(Type::Literal(l)) => l.base() == Type::String,
            _ => false,
        }
    }

    /// The product point of `xs.flat(depth)`.
    ///
    /// §23.1.3.13 peels exactly `depth` layers, so the product's
    /// container stands where the receiver's `depth`-th element layer
    /// stands, and its elements one layer below that; the product's
    /// bits memcpy from that layer.
    ///
    /// The depth used to be read as always 1, which is right only for
    /// `flat()` and `flat(1)`. Every other literal put both joins one
    /// layer off, landing a read in a class nobody is in — and an empty
    /// class defaults narrow, so f64 bits came back as integers:
    /// `flat(0)` (a shallow clone, the `slice` shape) went one layer
    /// too deep, `flat(2)` one layer too shallow.
    ///
    /// A bare `flat()` and a computed depth both keep the one-layer
    /// join: the checker requires a literal to peel `Array<>` layers
    /// statically, so a non-literal never reaches a typed lane.
    pub(super) fn flat_result_key(
        &mut self,
        eid: ExprId,
        args: &[ExprId],
        recv: SlotKeyId,
    ) -> SlotKeyId {
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        let depth = match args.first().map(|a| self.ast.get_expr(*a)) {
            Some(Expr::Number(d)) if *d >= 0.0 && d.fract() == 0.0 && *d <= 16.0 => *d as usize,
            _ => 1,
        };
        let mut layer = recv;
        for _ in 0..depth {
            layer = self.keys.elem(layer);
        }
        self.uf
            .union(&self.keys, self.keys.elem(anon), self.keys.elem(layer));
        self.uf.union(&self.keys, anon, layer);
        anon
    }

    /// The product point of `xs.flatMap(cb)`, joined to whichever point
    /// of the callback supplies its elements.
    ///
    /// A callback answering a non-array acts like `[U]` per ES
    /// §23.1.3.11 step 8.d, so its
    /// return IS an element rather than a container holding one.
    /// Spelling that case the array way named the element of a scalar,
    /// a class nothing else is in, so the product never joined the
    /// binding that received it and the two disagreed on width.
    pub(super) fn flat_map_result_key(&mut self, eid: ExprId, args: &[ExprId]) -> SlotKeyId {
        let anon = self.keys.anon(eid.0);
        self.mark_containerish(anon);
        let aek = self.keys.elem(anon);
        match args.first().and_then(|a| self.callee_fn_name(*a)) {
            Some(cb) => {
                let rk = self.keys.ret(&cb);
                let elem_src = if self.cb_returns_array(args[0]) {
                    // Walking the returned array's elements IS container
                    // evidence on the callback's ret point. Without the
                    // mark, an identity callback (`(x) => x`) left the
                    // `return x` guarded edge and the param's nested
                    // edge dormant — the ret's annotation-seeded f64
                    // class never reached the receiver's inner blocks,
                    // and the inner walk f64-read their i64 slots as
                    // denormals.
                    self.mark_containerish(rk);
                    self.keys.elem(rk)
                } else {
                    rk
                };
                self.uf.union(&self.keys, aek, elem_src);
            }
            None => self.c_seeds.push(aek),
        }
        anon
    }
}

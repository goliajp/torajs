//! Speculative class-method rewrite demotion.
//!
//! `desugar_classes` rewrites `x.m(a)` into `__cm_<C>__m(x, a)`
//! (single owner) or `__dispatch_m(x, a)` (inheritance chain) purely
//! by method NAME — no type info exists pre-check. When `x` later
//! checks as a builtin container (Map / Set / Array / ...), that
//! rewrite was wrong: the call must dispatch to the builtin method,
//! not the user class's (`m.get(1)` on a `Map` must never become
//! `__cm_Holder__get(m, 1)` just because some class declares `get`).
//!
//! Mechanism, three hops with one decision point:
//!   1. desugar (`record_speculative_rewrite`) — before overwriting
//!      the call node, clone the ORIGINAL member-call shape into a
//!      fresh arena node (the `Expr::Member` callee node is left
//!      intact by the rewrite) and record `call → alt` in
//!      `Ast::speculative_cm_rewrites`. `this` / `__this` receivers
//!      are skipped — their type is always the enclosing class.
//!   2. check (`Checker::try_demote_cm_rewrite`) — at the Call arm,
//!      if the call is recorded and the receiver's checked type is a
//!      builtin container, typecheck the alt node instead (the full
//!      builtin member table applies) and record the demotion in
//!      `Checker::demoted_cm_rewrites`. This is the ONLY decision
//!      point; everything downstream consumes it.
//!   3. ssa_lower — restores the member-call shape in its owned AST
//!      at exactly the demoted ExprIds (before monomorphization, so
//!      cloned generic bodies inherit the restored shape; a clone's
//!      own demoted calls after its check), then lowering and
//!      num_width hit the regular builtin arms with no special-casing.
//!      Restoring takes the call out of `speculative_cm_rewrites`, so
//!      the table only holds calls still in the rewrite shape: a later
//!      check that walks a restored call reads a plain member call. num_width additionally bypasses its
//!      `any_class_owns_method("get")` name gate for demoted sites —
//!      the demotion is typed receiver evidence, stronger than the
//!      name guess the gate defends against.

use crate::ast::PropKey;
use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};

mod this_field;
pub(crate) use this_field::{receiver_is_this_builtin_field, this_enclosing_classes};

/// Record the original member-call shape of a name-based class-method
/// rewrite (hop 1 above). Called by `desugar_classes` just before it
/// overwrites `ast.exprs[call_idx]` with the mangled-ident call. The
/// alt node's callee still points at the intact `Expr::Member` node
/// (or at the assertion on it, when `asserted`); its args are the
/// original user args (receiver not prepended).
pub(crate) fn record_speculative_rewrite(
    ast: &mut Ast,
    call_idx: usize,
    callee_id: ExprId,
    obj_id: ExprId,
    args: &[ExprId],
    asserted: bool,
) {
    let recv_is_this = matches!(&ast.exprs[obj_id.0 as usize], Expr::This)
        || matches!(&ast.exprs[obj_id.0 as usize], Expr::Ident(n) if n == "__this");
    if recv_is_this {
        // No demotion decision exists for a `this` receiver, but the
        // intact Member callee still matters: the cmany twin mint
        // restores the member-call shape from it inside a cloned
        // any-receiver body (RFC 20260804 blade 2). The super-call
        // rewrite produces the same `__cm_` call shape WITHOUT an
        // entry here — that absence is how the mint tells a
        // (dynamic-by-spec) method call from a (static-by-spec)
        // super call.
        ast.cm_this_static_calls
            .insert(ExprId(call_idx as u32), callee_id);
        // a type asserted on the read (`(this.m as F)()`) is the method
        // call only when the face is the method's own, which the checker
        // decides on the original
        if !asserted {
            return;
        }
    }
    let alt = ast.add_expr(Expr::Call {
        callee: callee_id,
        args: args.to_vec(),
    });
    ast.speculative_cm_rewrites
        .insert(ExprId(call_idx as u32), alt);
}

/// Builtin container / primitive types whose method calls must never
/// dispatch to a same-named user-class method. Primitives (Number /
/// Boolean / BigInt) were previously omitted on the "no false-reject
/// evidence" assumption; test262 evidence (rotation 106 probe:
/// `class X { toString() { … } }` then `(3).toString()` /
/// `"hi".toString()` / `true.toString()`) shows the same shape does
/// silent-reject on them — the speculative `__cm_X__toString` rewrite
/// requires `arg 0: ClassRef("X")` and rejects the primitive receiver
/// at the checker's arg-admit gate. Demoting sends the call back
/// through the primitive method surface (`Number.prototype.toString`,
/// `String.prototype.toString`, `Boolean.prototype.toString`) which
/// the interception arms in `ssa_lower_call_universal_methods` are
/// already wired for. A host namespace object (`process`,
/// `process.stdout`) is no instance of any class either: a class of the
/// program owning `cwd` or `write` must not take `process.cwd()`.
fn is_builtin_container_ty(t: &Type) -> bool {
    matches!(
        t,
        Type::Object(_)
            | Type::Map(..)
            | Type::Set
            | Type::WeakMap
            | Type::WeakSet
            | Type::Array(_)
            | Type::String
            | Type::Promise(_)
            | Type::MapIter(..)
            | Type::ArrIter
            | Type::RegExp
            | Type::Date
            | Type::Number
            | Type::Boolean
            | Type::BigInt
    )
}

/// Whether the receiver `recv` asserts a type on an `any` value
/// (`(a as P).get()`, `(a as P)!.get()`). The assertion converts
/// nothing, so the value is whatever the `any` held, an instance of no
/// class or of another one included, and the call reads the value's
/// own member by name, as it does on the `any` itself. `expr_types` has
/// the receiver typed.
pub(crate) fn asserts_out_of_any(
    ast: &Ast,
    expr_types: &std::collections::HashMap<ExprId, Type>,
    mut recv: ExprId,
) -> bool {
    while let Expr::As { expr, ty_ann } = ast.get_expr(recv)
        && ty_ann == "__nonnull__"
    {
        recv = *expr;
    }
    matches!(ast.get_expr(recv), Expr::As { expr, ty_ann }
        if ty_ann != "__nonnull__" && matches!(expr_types.get(expr), Some(Type::Any)))
}

impl Checker {
    /// Demotion decision point (hop 2 above). Returns `Some(result)`
    /// when the call demotes — the caller returns it verbatim —
    /// `None` when the speculative rewrite stands. Every receiver shape
    /// is probed (checker state keys on the ExprId, so a second
    /// `type_of` re-inserts the same values). A receiver whose `type_of`
    /// errors never demotes (the original path surfaces its own error).
    pub(crate) fn try_demote_cm_rewrite(
        &mut self,
        ast: &Ast,
        eid: ExprId,
        args: &[ExprId],
    ) -> Option<Result<Type, String>> {
        let &alt_id = ast.speculative_cm_rewrites.get(&eid)?;
        debug_assert!(!crate::check_monomorph_clone_tables::restored(
            ast, eid, alt_id
        ));
        if !self.asserted_face_is_own(ast, alt_id) {
            self.demoted_cm_rewrites.insert(eid, alt_id);
            return Some(self.type_of(ast, alt_id));
        }
        let &recv_eid = args.first()?;
        // Primitive literals (`(3).toString()` / `true.toString()` /
        // `10n.toString()` / `"hi".toString()`) are pure-typed like
        // Ident / Member — their `type_of` is a self-lookup with no
        // affine bookkeeping, so the probe is safe. Pre-fix these were
        // rejected here and never demoted, so the speculative
        // `__cm_<C>__toString` (name-owned by some user class) survived
        // and the checker's arg-admit gate rejected the primitive
        // receiver at "expected ClassRef(...), got Number|Boolean|
        // BigInt|String".
        // Call receivers (S2.34): `ref(42).next()` / `new C().m(…).next()`
        // — the receiver is a call RESULT, typed Any whenever the callee
        // is a fn value read off a prototype / accessor. The speculative
        // `__cm___Gen%*__next(recv)` rewrite was a guaranteed reject
        // ("expected ClassRef(__Gen%…), got Any"). Probing a Call's
        // type_of is double-probe-safe: every mutation on the call-check
        // path keys on the ExprId and re-inserts the same value
        // (expr_types / generic_call_instantiations / arity_pad_count /
        // demoted_cm_rewrites / t28 pad) — the consuming-params move
        // bitmap retired in chunk 568, so no affine state double-counts.
        // As receivers (刀 5b follow-up to S2.34): `(f() as any).next()`
        // — the cast is a pure type override over an expression the
        // Call arm already probes safely; without it the speculative
        // `__cm___Gen%*__next(recv)` rewrite survived and rejected at
        // "expected ClassRef(__Gen%…), got Any".
        // Runtime-construct receivers (rotation 394): `new K().m()`
        // where `K` holds a value rather than naming a class. The
        // result is `Any` by construction (§7.2.4 IsConstructor is a
        // run-time question), so it demotes — and it MUST, or the
        // speculative `__cm_<C>__m(recv)` survives and the call
        // silently answers some unrelated class's method body just
        // because that class is the only one owning the name. The
        // probe walks the same sub-expressions an `Expr::Call`
        // receiver does, under the same double-probe reasoning.
        // Rotation 689 — every receiver shape is probed. This used to be
        // a whitelist (Ident / Member / Call / As / literals / ...) on
        // the grounds that a second `type_of` might double-count affine
        // bookkeeping; that state retired in chunk 568, and the Call arm
        // already double-probes arbitrary argument shapes. What the
        // whitelist left out ran the only-owner class's method body on a
        // receiver that is no instance of it: `new Boolean(0).valueOf()`
        // (the `Expr::New` left after desugar is always a built-in
        // constructor — a user class's `new C()` is `Call __new_C` by
        // now), `xs[0].valueOf()` on an `any[]`, `(c ? a : b).valueOf()`,
        // `(a ?? b).valueOf()` — all answered 7 from `class P { valueOf()
        // { return 7 } }`, silently.
        let Ok(recv_ty) = self.type_of(ast, recv_eid) else {
            return None;
        };
        // 刀 4 (RFC 20260714-t262-top-clusters) — an Any receiver
        // demotes too: the member-call shape routes through
        // route_early's any-member arm into the runtime dispatcher,
        // which resolves REAL class methods through the class-methods
        // table (struct_method) — the static `__cm_<C>__m(any_recv)`
        // form was a guaranteed checker reject ("expected Struct,
        // got Any").
        // RFC 20260715-nominal-class-identity — the speculative rewrite
        // is keyed on the METHOD NAME alone (desugar runs before any
        // type is known), so `plain.m()` on a plain `{a: 1}` became
        // `__cm_C__m(plain)` whenever some class C owned an `m` — and
        // the struct-prefix subtype rule then admitted the receiver,
        // answering C's method body. A bare `Struct` is an object
        // literal or a `type P = {...}` alias: it is an instance of NO
        // class, however closely its shape matches one. Demote, and the
        // member checker rejects the call loudly.
        //
        // Exemption (rotation 179): "a class instance types as
        // `ClassRef`" holds for NON-generic classes only — a generic
        // class instantiation resolves structurally (check_type_ann
        // generic.rs substitutes `C<args>` field-by-field into a
        // `Type::Struct`; ClassRef is minted only for the recursive
        // back-edge). A Struct receiver whose field-name sequence
        // matches a generic CLASS declaration is that class's instance
        // shape — demoting it rejects every method call on generic
        // class instances. A plain literal that spells out a generic
        // class's exact field list still slips through to the
        // struct-prefix rule (narrow known face; the real fix is
        // nominal identity for generic instantiations, recorded L3b).
        let steals_by_shape = match &recv_ty {
            Type::Struct(fields) => !self.struct_is_generic_class_shape(ast, fields),
            _ => false,
        };
        // an instance admitted into the receiver's class from another class
        // may read the member from no method body of the chain
        let crossed = crate::check_assignable::class_crossing::alt_method(ast, alt_id)
            .is_some_and(|m| crate::check_assignable::class_crossing::misses_body(&recv_ty, m));
        if !is_builtin_container_ty(&recv_ty)
            && !matches!(recv_ty, Type::Any)
            && !steals_by_shape
            && !crossed
            && !asserts_out_of_any(ast, &self.expr_types, recv_eid)
        {
            // a body checked more than once (a clone's closure, a let-widen
            // round) lowers off its last check's types, so the last decision
            // stands
            self.demoted_cm_rewrites.remove(&eid);
            return None;
        }
        self.demoted_cm_rewrites.insert(eid, alt_id);
        Some(self.type_of(ast, alt_id))
    }

    /// Over the original call `alt` of a rewrite whose callee asserts a
    /// type on the method read (`(c.m as F)()`), is the asserted face
    /// the face the read has? True when nothing is asserted.
    fn asserted_face_is_own(&mut self, ast: &Ast, alt: ExprId) -> bool {
        let Expr::Call { callee, .. } = ast.get_expr(alt) else {
            return true;
        };
        let mut member = *callee;
        let mut asserted = false;
        while let Expr::As { expr, ty_ann } = ast.get_expr(member) {
            asserted |= ty_ann != "__nonnull__";
            member = *expr;
        }
        if !asserted {
            return true;
        }
        let face = self.type_of(ast, *callee);
        let own = self.type_of(ast, member);
        matches!((face, own), (Ok(f @ Type::Function(..)), Ok(o)) if f == o)
    }

    /// True iff the receiver's field-name sequence equals some generic
    /// CLASS declaration's field list (`generic_alias_decls` holds both
    /// generic classes and generic `type` aliases; `ast.class_parents`
    /// keeps only real classes). Field TYPES are ignored — each
    /// instantiation substitutes its own args. Order-sensitive by
    /// construction: the factory builds instances in declaration order.
    fn struct_is_generic_class_shape(&self, ast: &Ast, fields: &[(PropKey, Type)]) -> bool {
        self.generic_alias_decls
            .iter()
            .any(|(name, (_tps, decl_fields, ..))| {
                ast.class_parents.contains_key(name)
                    && decl_fields.len() == fields.len()
                    && decl_fields
                        .iter()
                        .zip(fields)
                        .all(|((dn, _), (rn, _))| dn == rn)
            })
    }
}

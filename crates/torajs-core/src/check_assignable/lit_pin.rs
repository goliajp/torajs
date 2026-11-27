//! Where an object literal is built in the layout of the slot that
//! stores it, one table both sides read.
//!
//! The lowering pins a literal written at some positions to the slot's
//! declared layout (`LowerCtx::pin_declared`): its fields are cast or
//! boxed into the slot's own slots as it is built, so no cell of the
//! literal's own layout reaches the slot's readers. The checker skips
//! noting the literal's own field-name sequence only there
//! (`class_crossing::literal_scope`). Everywhere else the literal is a
//! cell of its own layout, and is noted as any other value is.
//!
//! The checker keeps every literal whose note it skipped (`Exempt`,
//! handed to `Ast::lit_pins`); a build with debug assertions checks,
//! once a program is lowered, that the lowering pinned each of them.

use crate::ast::{Ast, ExprId, PropKey};
use crate::check::Type;

/// A position a value is stored from into a slot of a declared type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LitSite {
    /// `const x: T = v`, a module binding's included
    LetAnnotated,
    /// `return v` from a function with a declared return type
    Return,
    /// `x = v` into a local or module binding
    AssignIdent,
    /// `o.f = v`
    AssignField,
    /// an argument of a call
    CallArg,
    /// an argument of `xs.push(v)` / `xs.unshift(v)`
    ArrayPushArg,
    /// an argument of an optional call `f?.(v)`
    OptCallArg,
    /// an argument of a call through a callee typed as a function whose
    /// parameter list ends in a rest parameter
    RestCalleeArg,
    /// `v as T`, `named` when `T` is a type's name (`as_named`)
    AsCast { named: bool },
    /// an element of an array literal (spread elements included)
    ArrayElem,
    /// a field value of an object literal
    ObjectField,
}

/// Whether the lowering builds an object literal written at `site` in
/// the layout of the slot that stores it.
pub(crate) const fn pins(site: LitSite) -> bool {
    match site {
        LitSite::LetAnnotated
        | LitSite::Return
        | LitSite::AssignIdent
        | LitSite::AssignField
        | LitSite::CallArg
        | LitSite::ArrayElem
        | LitSite::ObjectField => true,
        LitSite::AsCast { named } => named,
        // the pushed value is lowered as it is and cast into the
        // element type, a cell of its own layout
        LitSite::ArrayPushArg => false,
        // a closure callee takes them boxed, through its boxed entry
        LitSite::OptCallArg => false,
        // a rest-tail callee value is called through its boxed entry,
        // the arguments packed one by one into an `any` argv
        // (`emit_variadic_boxed_call` / `lower_variadic_call`, both over
        // `pack_any_argv`); a direct call of a declared function with a
        // rest parameter does pin, and is listed here too, which only
        // costs its literal a by-name read
        LitSite::RestCalleeArg => false,
    }
}

/// Whether the lowering stores a field value of type `from` in the slot
/// the declared type gives the field (of type `to`), exactly one of the
/// two `any`, in that slot's own representation. A literal written at a
/// position that pins is built in the slot's layout only when every
/// such field does: `resolve_objlit_layout` takes the declared layout
/// only when each lowered field fits its slot, and otherwise lays the
/// literal out on its own.
///
/// Into an `any` slot, a number or boolean is boxed (its C4 arm), a
/// `null` / `undefined` literal fits any slot, and a heap object (an
/// object, an array, a declared class's instance, a bigint) is boxed by
/// `any_slot::box_heap_value`. That boxing skips a closure and a string
/// view (`Substr`), which the checker cannot tell from a string. From
/// an `any` value, a number, boolean, string or bigint slot unboxes it
/// (the hint's unbox arm); an object or array slot casts it only where
/// the lowering finds the slot's written annotation
/// (`declared::cast_member`), which the checker does not see, and a
/// function slot never takes it. Every other pair is taken as not
/// pinned.
pub(crate) fn field_pins(to: &Type, from: &Type) -> bool {
    match (to, from) {
        (Type::Any, Type::Any) => true,
        (Type::Any, v) => match v {
            Type::Number | Type::Boolean | Type::Null | Type::Undefined => true,
            Type::Struct(_) | Type::Array(_) | Type::BigInt => true,
            Type::ClassRef(_) => super::class_crossing::declared(v),
            _ => false,
        },
        (s, Type::Any) => matches!(
            s,
            Type::Number | Type::Boolean | Type::String | Type::BigInt
        ),
        _ => true,
    }
}

/// Whether every field `to_fields` and `from_fields` share by name,
/// exactly one side typed `any`, is one [`field_pins`] stores in the
/// slot's own representation.
pub(crate) fn fields_pin(to_fields: &[(PropKey, Type)], from_fields: &[(PropKey, Type)]) -> bool {
    to_fields.iter().all(|(n, t)| {
        (from_fields.iter())
            .find(|(k, _)| k == n)
            .is_none_or(|(_, f)| field_pins(t, f))
    })
}

/// The position of an argument of the call `call` through `callee`,
/// whose checked type is `callee_ty`: an array's `push` / `unshift`
/// (any method so named, which only notes more) lowers its arguments
/// on their own, and an optional call and a call of a rest-tail
/// callee box them for the callee's boxed entry.
pub(crate) fn call_site(
    ast: &Ast,
    call: ExprId,
    callee: ExprId,
    callee_ty: Option<&crate::check::Type>,
) -> LitSite {
    use crate::ast::Expr;
    use crate::check::Type;
    if matches!(ast.get_expr(call), Expr::OptCall { .. })
        || ast.optchain.callee_calls.contains(&call)
    {
        return LitSite::OptCallArg;
    }
    let f = match callee_ty {
        Some(Type::Nullable(inner, _)) => Some(&**inner),
        t => t,
    };
    if let Some(Type::Function(ps, _)) = f
        && matches!(ps.last(), Some(Type::Rest(_)))
    {
        return LitSite::RestCalleeArg;
    }
    match ast.get_expr(callee) {
        Expr::Member { name, .. } if matches!(name.as_str(), "push" | "unshift") => {
            LitSite::ArrayPushArg
        }
        _ => LitSite::CallArg,
    }
}

/// Whether the cast target `ann` is written as a type's name, the only
/// cast target a literal is laid out in.
pub(crate) fn as_named(ann: &str) -> bool {
    let ann = ann.trim();
    !ann.is_empty()
        && ann
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '$')
}

/// The literals the checker took as built in their slot's layout.
#[derive(PartialEq, Debug, Clone, Default)]
pub struct Exempt {
    #[cfg(any(debug_assertions, test))]
    pub(crate) ids: std::collections::BTreeSet<ExprId>,
}

impl Exempt {
    #[inline]
    pub(crate) fn insert(&mut self, _eid: ExprId) {
        #[cfg(any(debug_assertions, test))]
        self.ids.insert(_eid);
    }
}

/// The object literals the lowering built at least once in their own
/// layout rather than a slot's declared one. A body lowered twice (a
/// tail-call copy, say) may pin a literal in one copy only, so one
/// unpinned build is enough.
#[cfg(any(debug_assertions, test))]
#[derive(Default)]
pub(crate) struct Built {
    pub(crate) unpinned: std::collections::BTreeSet<ExprId>,
}

#[cfg(any(debug_assertions, test))]
thread_local! {
    static BUILT: std::cell::RefCell<Built> = std::cell::RefCell::new(Built::default());
}

/// The lowering built the object literal `eid`, in a slot's declared
/// layout when `pinned`.
#[inline]
pub(crate) fn built(_eid: ExprId, _pinned: bool) {
    #[cfg(any(debug_assertions, test))]
    BUILT.with(|b| {
        if !_pinned {
            b.borrow_mut().unpinned.insert(_eid);
        }
    });
}

/// Run `f`, the lowering of the program `ast` is the checked AST of,
/// then panic on a literal the checker took as built in its slot's
/// layout that the lowering built in its own. A literal the lowering
/// never builds (a body only a clone of which is lowered, say) makes
/// no cell of either layout.
pub(crate) fn lowering<R>(ast: &Ast, f: impl FnOnce() -> R) -> R {
    #[cfg(not(debug_assertions))]
    let _ = ast;
    #[cfg(debug_assertions)]
    BUILT.with(|b| *b.borrow_mut() = Built::default());
    let r = f();
    #[cfg(debug_assertions)]
    BUILT.with(|b| assert_pinned(ast, &b.borrow()));
    r
}

#[cfg(any(debug_assertions, test))]
pub(crate) fn assert_pinned(ast: &Ast, built: &Built) {
    let unpinned: Vec<String> = (ast.lit_pins.ids.iter())
        .filter(|e| built.unpinned.contains(e))
        .map(|e| super::class_crossing::place(ast, *e))
        .collect();
    if !unpinned.is_empty() {
        panic!(
            "layout-pin-assert: these literals were taken as built in their slot's layout, and the lowering built them in their own:\n{}",
            unpinned.join("\n")
        );
    }
}

#[cfg(test)]
mod tests;

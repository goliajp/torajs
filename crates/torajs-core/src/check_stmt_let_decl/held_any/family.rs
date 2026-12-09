//! The heap types whose bindings hold an `any` value as a box.
//!
//! `const m: Map<string, number> = a` with `a: any` converts nothing
//! (§14.3.1.2): `m` is whatever `a` holds, which need not be a Map. A
//! slot at the Map's own layout would read that value as a Map pointer,
//! so the binding holds the box, as one of an object type, a class, a
//! function type or an array does (`super`), and every read of it takes
//! the any lanes, where §13.3.2 / §13.15.3 answer per the value's real
//! kind. The declared type stays the binding's type for the TypeScript
//! rules (`super::face`).

use crate::check::Type as T;
use crate::ssa::Type;

/// Whether `t` is one of the heap types whose binding holds the box
/// its `any` initializer hands it.
pub(crate) fn heap_family(t: &T) -> bool {
    matches!(
        t,
        T::BigInt
            | T::Map(..)
            | T::Set
            | T::WeakMap
            | T::WeakSet
            | T::WeakRef
            | T::Date
            | T::RegExp
            | T::Promise(_)
            | T::Symbol
            | T::MapIter(..)
            | T::ArrIter
            | T::Object("Response")
    )
}

/// The lowering mirror of [`heap_family`]: the SSA slot types those
/// annotations parse to.
pub(crate) fn heap_slot(t: &Type) -> bool {
    matches!(
        t,
        Type::BigInt
            | Type::Map
            | Type::Set
            | Type::WeakMap
            | Type::WeakSet
            | Type::WeakRef
            | Type::Date
            | Type::RegExp
            | Type::Promise
            | Type::Symbol
            | Type::MapIter
            | Type::ArrIter
            | Type::Response
    )
}

/// Whether `ann` is an array whose literal with an element of unknown
/// type keeps the `any[]` its inference gave it
/// (`super::super::any_layout_slot`): an array of an object type or a
/// class, or of one of the heap types. A literal stores its elements as
/// they are (§13.2.4.1) and the annotation converts none of them, so an
/// element slot at the heap type's own layout would read whatever value
/// is there as that type's pointer.
pub(crate) fn held_elem_array(ann: &T) -> bool {
    super::super::any_layout_slot::struct_elem_array(ann)
        || matches!(ann, T::Array(el) if heap_family(el))
}

/// The lowering mirror of [`held_elem_array`]: the element layout of an
/// array whose literal with an `any` element stays an `any` array.
pub(crate) fn held_elem_layout(l: &Type) -> bool {
    matches!(l, Type::Obj(_)) || heap_slot(l)
}

/// The element type a binding of type `ty` annotated `ann` keeps for
/// the TypeScript rules when its literal made it `any[]`
/// ([`held_elem_array`]) and the element is one of the heap types: its
/// element reads (`Checker::note_held_elem_read`) are refused what the
/// declared element type refuses.
pub(crate) fn held_elem_decl(c: &crate::check::Checker, ann: Option<&str>, ty: &T) -> Option<T> {
    if !matches!(ty, T::Array(el) if **el == T::Any) {
        return None;
    }
    let (aliases, generic) = (&c.aliases, &c.generic_alias_decls);
    match crate::check_type_ann::resolve_type_ann_decl(ann?, aliases, &[], generic)? {
        T::Array(el) if heap_family(&el) => Some(*el),
        _ => None,
    }
}

/// The element type the binding `name`, declared `ann` with `init` and
/// typed `ty`, keeps for its element reads ([`held_elem_of`]): the one
/// [`held_elem_decl`] gives it, or, for an array pattern's group temp
/// over a read of a held array (`const [p] = c` with `c: string[]`
/// holding an `any` value), the element type that array declares. The
/// temp steps the value into an `any[]`
/// (`crate::check_stmt_let_decl_destr_lane`), so `p` is refused what an
/// element of `c` is.
pub(crate) fn note_elem_decl(
    c: &mut crate::check::Checker,
    ast: &crate::ast::Ast,
    (name, ann, init): (&str, Option<&str>, crate::ast::ExprId),
    ty: &T,
) -> Option<T> {
    let stepped = ann.is_none() && c.iter_destr_srcs.contains_key(&init);
    let el = held_elem_decl(c, ann, ty).or_else(|| {
        let group = stepped && matches!(ty, T::Array(el) if **el == T::Any);
        match super::face::face(c, ast, init).filter(|_| group)? {
            T::Array(el) => Some(*el),
            _ => None,
        }
    })?;
    c.held_any.elems = true;
    if c.scopes.len() == 1 {
        (c.held_any.elem_globals).insert(name.to_string(), el.clone());
    }
    Some(el)
}

/// The element type [`held_elem_decl`] gave the binding `obj` names.
pub(crate) fn held_elem_of<'c>(
    c: &'c crate::check::Checker,
    ast: &crate::ast::Ast,
    obj: crate::ast::ExprId,
) -> Option<&'c T> {
    let crate::ast::Expr::Ident(name) = ast.get_expr(obj) else {
        return None;
    };
    if !c.held_any.elems {
        return None;
    }
    match c.scopes.iter().rev().find_map(|s| s.get(name)) {
        Some(info) => info.held_elem.as_ref(),
        None => c.held_any.elem_globals.get(name),
    }
}

/// Whether a member read through a held value declared `recv` is
/// answered by the per-family member tables, as on a typed receiver.
pub(crate) fn table_read(recv: &T) -> bool {
    matches!(recv, T::Number | T::String | T::Boolean | T::Function(..)) || heap_family(recv)
}

/// What the parser's read of an awaited value faces when the awaited
/// operand faces `t`: a held `Promise<T>` settles to a `T`.
pub(super) fn settled(t: T) -> Option<T> {
    match t {
        T::Promise(t) => Some(*t),
        _ => None,
    }
}

impl crate::check::Checker {
    /// The type of `v as T` (`eid`, with `v` the expression `inner`)
    /// when `v` is an `any` value and `T` one of the heap types: the
    /// assertion converts nothing, so it is the box, read by name, and
    /// `T` is its type for the TypeScript rules (`super::face`).
    pub(crate) fn held_cast(
        &mut self,
        (eid, inner): (crate::ast::ExprId, crate::ast::ExprId),
        t: T,
    ) -> T {
        let heap = match &t {
            T::Nullable(t, _) => heap_family(t),
            t => heap_family(t),
        };
        if !heap || self.expr_types.get(&inner) != Some(&T::Any) {
            return t;
        }
        self.held_any.reads.insert(eid, t);
        T::Any
    }

    /// Note the element read `eid` of `obj` when `obj` names a binding
    /// [`held_elem_decl`] gave a declared element type: the read is typed
    /// `any`, as the element is, and keeps that type for the TypeScript
    /// rules (`super::face`), as a read of a held binding does.
    pub(crate) fn note_held_elem_read(
        &mut self,
        ast: &crate::ast::Ast,
        (eid, obj): (crate::ast::ExprId, crate::ast::ExprId),
    ) {
        if let Some(el) = held_elem_of(self, ast, obj).cloned() {
            self.held_any.reads.insert(eid, el);
        }
    }

    /// The type a binding with no annotation takes from its initializer
    /// `init` when that is such an assertion: the asserted type, as the
    /// same annotation would declare it, so the binding holds the box
    /// (`super::super::any_layout_slot::holds_any`) and its reads keep
    /// the type for the TypeScript rules.
    pub(crate) fn held_cast_decl(
        &self,
        ast: &crate::ast::Ast,
        init: crate::ast::ExprId,
    ) -> Option<T> {
        let held = self.held_any.reads.get(&init).cloned();
        held.filter(|_| matches!(ast.get_expr(init), crate::ast::Expr::As { .. }))
    }
}

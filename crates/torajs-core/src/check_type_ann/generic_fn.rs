//! The type parameters of a generic function type (`<T>(x: T) => T`).
//!
//! The parser spells each one as a reserved `__gT<n>` minted once per
//! binding (`Ast::generic_fn_type_params`), which the resolver reads as
//! a `TypeVar` when no declaration claims the name. A slot of such
//! a type holds one function that serves every instantiation a caller
//! picks, so the value the slot carries types each of them `any`
//! ([`erase`]); the open form, which keeps them, is for the checks that
//! hold a function against the signature ([`slot`]).

use crate::ast::type_ann::alias::alias_target;
use crate::ast::type_ann::fnsig::is_generic_fn_type_param;
use crate::check::Type;

pub(crate) mod slot;

/// The type `name` denotes with the type parameters of a generic
/// function type in it left open as `TypeVar`s, which every other
/// entry reads as `any`.
pub(crate) fn resolve_type_ann_open(
    name: &str,
    aliases: &std::collections::HashMap<String, Type>,
    generic_aliases: &crate::check::GenericAliasMap,
) -> Option<Type> {
    let mut in_flight = std::collections::HashSet::new();
    super::resolve_type_ann_inner(name, aliases, &[], generic_aliases, &mut in_flight)
}

/// `ty` with every generic function type parameter in it at `any`.
pub(crate) fn erase(ty: Type) -> Type {
    if holds(&ty) { replace(&ty) } else { ty }
}

/// Does `ty` name a generic function type parameter anywhere?
pub(crate) fn holds(ty: &Type) -> bool {
    match ty {
        Type::TypeVar(n) => is_generic_fn_type_param(n),
        Type::Array(t)
        | Type::MapIter(t)
        | Type::Rest(t)
        | Type::Nullable(t, _)
        | Type::Promise(t) => holds(t),
        Type::Map(k, v) | Type::Dict(k, v) => holds(k) || holds(v),
        Type::Function(ps, r) => ps.iter().any(holds) || holds(r),
        Type::Union(ms) => ms.iter().any(holds),
        Type::Struct(fs) => fs.iter().any(|(_, t)| holds(t)),
        Type::ClassRef(name) => instantiated_at_one(name),
        _ => false,
    }
}

/// Does the annotation spell a generic function type parameter?
pub(crate) fn mentions(ann: &str) -> bool {
    words(ann).any(is_generic_fn_type_param)
}

/// Is the class `name` a generic class instantiated at a generic
/// function type parameter (`Box<__gT1>`)? A bare name never is: a
/// minted parameter resolves to a `TypeVar`, so a class spelled
/// `__gT1` is one the program declared.
fn instantiated_at_one(name: &str) -> bool {
    name.contains('<') && mentions(name)
}

/// Is `name`, an instantiation of the generic declaration whose fields
/// are `fields`, one at a generic function type parameter (`Box<__gT1>`)?
/// Each instantiation the callers pick (`Box<number>`, `Box<string>`)
/// has its own field layout, so the one function in the slot reads it on
/// the any lane; `Box<any>` would be yet another layout, read off the
/// wrong offsets. A bare alias (`type L<T> = T[]`) has no layout of its
/// own and expands as usual.
pub(crate) fn at_a_slot_param(name: &str, fields: &[(crate::ast::PropKey, String)]) -> bool {
    alias_target(fields).is_none() && mentions(name)
}

fn words(ann: &str) -> impl Iterator<Item = &str> {
    ann.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '%'))
}

fn replace(ty: &Type) -> Type {
    let boxed = |t: &Type| Box::new(replace(t));
    match ty {
        Type::TypeVar(n) if is_generic_fn_type_param(n) => Type::Any,
        Type::Array(t) => Type::Array(boxed(t)),
        Type::MapIter(t) => Type::MapIter(boxed(t)),
        Type::Rest(t) => Type::Rest(boxed(t)),
        Type::Promise(t) => Type::Promise(boxed(t)),
        // `any` absorbs the nullish members a union adds to it
        Type::Nullable(t, n) => match replace(t) {
            Type::Any => Type::Any,
            t => Type::Nullable(Box::new(t), *n),
        },
        Type::Union(ms) => {
            let ms: Vec<Type> = ms.iter().map(replace).collect();
            if ms.contains(&Type::Any) {
                Type::Any
            } else {
                Type::Union(ms)
            }
        }
        Type::Map(k, v) => Type::Map(boxed(k), boxed(v)),
        Type::Dict(k, v) => Type::Dict(boxed(k), boxed(v)),
        Type::Function(ps, r) => Type::Function(ps.iter().map(replace).collect(), boxed(r)),
        Type::Struct(fs) => Type::Struct(fs.map_types_ref(replace)),
        // a back-edge to an instantiation at one ([`at_a_slot_param`])
        Type::ClassRef(name) if instantiated_at_one(name) => Type::Any,
        other => other.clone(),
    }
}

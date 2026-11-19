//! The heap tags a cell of a type wears.

use super::PlanTables;
use crate::ssa::{StructId, Type};

/// The tag a cell of layout `sid` wears when no class is named: the
/// lowest of the classes laid out as `sid`, else its anonymous stamp
/// (the split the object literal alloc stamps by).
pub(crate) fn sid_tag(t: &PlanTables<'_>, sid: StructId) -> u32 {
    (t.class_name_to_tag.iter())
        .filter(|(name, _)| t.aliases.get(*name) == Some(&Type::Obj(sid)))
        .map(|(_, &tag)| tag)
        .min()
        .unwrap_or_else(|| t.anon_stamp_pool.borrow_mut().assign_or_get(sid))
}

/// [`sid_tag`] where `sid` already has one, minting none: a tag minted
/// for a test would be worn by no cell.
pub(crate) fn known_sid_tag(t: &PlanTables<'_>, sid: StructId) -> Option<u32> {
    (t.class_name_to_tag.iter())
        .filter(|(name, _)| t.aliases.get(*name) == Some(&Type::Obj(sid)))
        .map(|(_, &tag)| tag)
        .min()
        .or_else(|| t.anon_stamp_pool.borrow().tag_of(sid))
}

/// The heap tag every value of the single-family heap type `ty` wears.
pub(crate) fn cell_tag(ty: Type) -> Option<torajs_abi::Tag> {
    use torajs_abi::Tag;
    Some(match ty {
        Type::Closure(_) => Tag::Closure,
        Type::Map => Tag::Map,
        Type::Set => Tag::Set,
        Type::Date => Tag::Date,
        Type::RegExp => Tag::RegExp,
        Type::Promise => Tag::Promise,
        Type::Symbol => Tag::Symbol,
        Type::BigInt => Tag::BigInt,
        Type::WeakRef => Tag::WeakRef,
        Type::WeakMap => Tag::WeakMap,
        Type::WeakSet => Tag::WeakSet,
        _ => return None,
    })
}

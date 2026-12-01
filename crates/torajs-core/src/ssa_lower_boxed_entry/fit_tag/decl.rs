//! The shape word of an array slot by what its annotation declares,
//! at each level whose layout reads its elements as `any`.

use std::collections::HashMap;

use crate::ast::type_ann::{array, kw};
use crate::ssa::{ArrLayouts, Type};

use super::super::kin::unwrap_ann;
use super::level;

/// The shape word of an array slot `param` of `name` whose test asks
/// `shape` of the layout ([`decl_level`]). A rest whose layout already
/// names its elements keeps the layout's word. A level the annotation
/// does not settle is counted in the boundary census.
pub(in super::super) fn decl_shape(
    (name, param): (&str, Option<&(String, Option<String>)>),
    ty: Type,
    (shape, rest): (Option<u64>, bool),
    tables: (&ArrLayouts, &HashMap<String, String>),
) -> Option<u64> {
    let (Type::Arr(a), Some(s)) = (ty, shape) else {
        return shape;
    };
    if rest && s != 0 {
        return shape;
    }
    let ann = param.and_then(|(_, a)| a.as_deref());
    let decl = ann.and_then(|a| peel_arr(unwrap_ann(a, tables.1)));
    let mut unread = None;
    let s = decl_level(tables.0[a.0 as usize], decl, tables, 0, &mut unread);
    if let (Some(why), Some((p, _)), true) = (unread, param, crate::boundary_census::on()) {
        let why = if ann.is_some() && decl.is_none() {
            "unpeeled"
        } else {
            why
        };
        crate::boundary_census::note("BE", name, None, &format!("arr-slot/{why}/{p}"));
    }
    Some(s)
}

/// [`level`] of an array slot whose annotation, one array level
/// peeled, is `decl`, at a level whose layout reads its elements as
/// `any` asking what the declaration does instead: an element layout
/// widens to `any` once the array may flow into `any`, and the body
/// still converts what it reads to the declared type. A declared
/// `number` level takes a block of raw numbers (`SLOT_KIND_NUM`), not
/// a block of boxes; `string`, `boolean` and an array level take a
/// block of their own kind; an `any` / `unknown` level takes any
/// block. Any other declaration, or none, takes any block as before
/// and names itself in `unread`.
fn decl_level(
    elem: Type,
    decl: Option<&str>,
    (arr_layouts, aliases): (&ArrLayouts, &HashMap<String, String>),
    depth: u32,
    unread: &mut Option<&'static str>,
) -> u64 {
    use torajs_abi::arr_kind::{SLOT_KIND_NONE, SLOT_KIND_NUM, SLOT_LEVEL_BITS};
    let heap = |tag: torajs_abi::Tag| u64::from(torajs_abi::ARR_KIND_HEAP) | (tag as u64) << 3;
    let decl = decl.map(|a| unwrap_ann(a, aliases));
    let inner = decl.and_then(peel_arr);
    if depth >= 4 {
        return SLOT_KIND_NONE;
    }
    let next = |elem, unread: &mut Option<&'static str>| {
        decl_level(elem, inner, (arr_layouts, aliases), depth + 1, unread) << SLOT_LEVEL_BITS
    };
    match (elem, decl) {
        (Type::Any, Some(kw::ANY | kw::UNKNOWN)) => u64::from(torajs_abi::ARR_KIND_UNSET),
        (Type::Any, Some(kw::NUMBER)) => SLOT_KIND_NUM,
        (Type::Any, Some(kw::STRING)) => heap(torajs_abi::Tag::Str),
        (Type::Any, Some(kw::BOOLEAN)) => u64::from(torajs_abi::ARR_KIND_BOOL),
        (Type::Any, Some(_)) if inner.is_some() => {
            heap(torajs_abi::Tag::Arr) | next(Type::Any, unread)
        }
        (Type::Any, d) => {
            *unread = Some(if d.is_some() { "other" } else { "no-ann" });
            u64::from(torajs_abi::ARR_KIND_UNSET)
        }
        (Type::Arr(b), _) => heap(torajs_abi::Tag::Arr) | next(arr_layouts[b.0 as usize], unread),
        _ => level(elem, arr_layouts, depth),
    }
}

/// The element annotation of `T[]`, `Array<T>` or `ReadonlyArray<T>`.
fn peel_arr(ann: &str) -> Option<&str> {
    let inner = array::suffix_array_elem(ann).or_else(|| {
        ["Array", "ReadonlyArray"]
            .into_iter()
            .find_map(|h| array::generic_args(ann, h))
    })?;
    Some(inner.trim())
}

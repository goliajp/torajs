//! Which parameter slots an argument cannot cross as it is, and the
//! layout test a struct-shaped one asks of it.

use crate::ast::type_ann::kw;
use crate::ssa::{self, Type};

mod decl;
pub(super) use decl::decl_shape;

/// The layout test a struct-shaped slot asks of its argument: the
/// class tag of the cell layout, behind `depth` levels of array.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FitTag {
    pub(crate) tag: u32,
    pub(crate) depth: u32,
    /// The rodata list of class tags a slot typed by a class admits
    /// (`kin`); the adapter gives every other struct-shaped slot the
    /// empty list, `None` only until it does.
    pub(crate) kin: Option<ssa::StringId>,
}

/// The [`FitTag`] of a struct-shaped slot type: a cell, or an array
/// of cells at any depth. `None` for every other type.
pub(crate) fn fit_tag(
    ty: Type,
    arr_layouts: &crate::ssa::ArrLayouts,
    sid_tag: &dyn Fn(ssa::StructId) -> u32,
) -> Option<FitTag> {
    let mut depth = 0;
    let mut t = ty;
    loop {
        match t {
            Type::Obj(sid) => {
                return Some(FitTag {
                    tag: sid_tag(sid),
                    depth,
                    kin: None,
                });
            }
            Type::Arr(a) => {
                depth += 1;
                t = arr_layouts[a.0 as usize];
            }
            _ => return None,
        }
    }
}

/// The run-time test one parameter slot asks of its argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SlotTest {
    /// The layout test of a struct-shaped slot.
    pub(crate) fit: Option<FitTag>,
    /// The shape word of an array slot over non-struct elements
    /// (`torajs_abi::arr_kind::SLOT_LEVEL_BITS`).
    pub(crate) shape: Option<u64>,
    /// The body reads `arguments`, or the slot's default is the twin's
    /// to run: a `number` slot does not keep the `undefined` sentinel
    /// there but hands the call to the twin, so a missing argument
    /// stays `undefined` in every read of it, or binds the default.
    pub(crate) undef_misses: bool,
    /// No run-time test proves the argument fits the typed body: every
    /// call is the twin's. A fn-typed slot calls its value through a
    /// typed entry no boxed value carries; a container slot whose
    /// declared type arguments its block does not record
    /// ([`unrecorded_args`]) would hand the body values of another kind.
    pub(crate) never: bool,
}

pub(crate) fn slot_test(
    ty: Type,
    arr_layouts: &crate::ssa::ArrLayouts,
    sid_tag: &dyn Fn(ssa::StructId) -> u32,
    undef_misses: bool,
) -> SlotTest {
    let fit = fit_tag(ty, arr_layouts, sid_tag);
    let shape = match ty {
        Type::Arr(a) if fit.is_none() => Some(level(arr_layouts[a.0 as usize], arr_layouts, 0)),
        _ => None,
    };
    SlotTest {
        fit,
        shape,
        undef_misses,
        never: matches!(ty, Type::FnSig(_) | Type::Closure(_)),
    }
}

/// The shape bits of one array level whose elements are `elem`, and of
/// every level under it. Past four levels nothing passes, and a heap
/// element other than a string or an array names no tag, so the test
/// sends such arguments to the twin.
fn level(elem: Type, arr_layouts: &crate::ssa::ArrLayouts, depth: u32) -> u64 {
    use torajs_abi::arr_kind::{SLOT_KIND_NONE, SLOT_LEVEL_BITS, SLOT_TAG_NONE};
    let heap = |tag: u64| u64::from(torajs_abi::ARR_KIND_HEAP) | tag << 3;
    if depth >= 4 {
        return SLOT_KIND_NONE;
    }
    match elem {
        Type::Any => u64::from(torajs_abi::ARR_KIND_UNSET),
        Type::I64 | Type::I32 => u64::from(torajs_abi::ARR_KIND_I64),
        Type::F64 => u64::from(torajs_abi::ARR_KIND_F64),
        Type::Bool => u64::from(torajs_abi::ARR_KIND_BOOL),
        Type::Str => heap(torajs_abi::Tag::Str as u64),
        Type::Arr(b) => {
            heap(torajs_abi::Tag::Arr as u64)
                | level(arr_layouts[b.0 as usize], arr_layouts, depth + 1) << SLOT_LEVEL_BITS
        }
        t if t.is_refcounted() => heap(SLOT_TAG_NONE),
        _ => SLOT_KIND_NONE,
    }
}

/// A slot an argument cannot cross without loss: a `number` /
/// `boolean` slot (or an integer one) handed a value of another kind,
/// which ToNumber / ToBoolean would turn into one nobody passed; a
/// string, array or one-heap-family slot ([`heap_tag`]) with no
/// literal default to substitute, which cannot hold `null` /
/// `undefined` / another kind of value; or a struct-shaped layout
/// (`fit`) the argument may not have; or a slot no argument crosses
/// (`never`). A rest slot asks the same of every argument it
/// collects, which an `any[]` rest takes as they are.
pub(super) fn lossy_slot(
    ty: Type,
    dflt: Option<&super::DfltLit>,
    test: SlotTest,
    rest: bool,
) -> bool {
    scalar_tags(ty, dflt, test.undef_misses).is_some()
        || test.never
        || dflt.is_none()
            && (test.fit.is_some()
                || heap_tag(ty).is_some()
                || match ty {
                    Type::Str => true,
                    Type::Arr(_) => !rest || test.shape != Some(0),
                    _ => false,
                })
}

/// [`lossy_slot`] of an argument slot typed `ty` with no literal
/// default, in a body that does not read `arguments`: whether the mono
/// adapter hands a call off `any` to the twin for this slot. The front
/// end mints a literal method's twin by the same verdict, which a test
/// holds it to.
pub fn arg_slot_lossy(ty: Type, arr_layouts: &crate::ssa::ArrLayouts, rest: bool) -> bool {
    lossy_slot(ty, None, slot_test(ty, arr_layouts, &|_| 0, false), rest)
}

/// A slot of `ty` declared `ann` whose declared type arguments the
/// block it takes does not record, so no run-time test can prove the
/// argument holds values of them: a `Promise<T>` settles after the
/// call and the typed `await` converts its value to `T` (§27.2.4.7
/// hands the value over as it is). A type argument of `any` asks
/// nothing; an annotation that names none (absent, or not spelled
/// `Name<...>`) proves nothing.
pub(super) fn unrecorded_args(
    ty: Type,
    ann: Option<&str>,
    aliases: &std::collections::HashMap<String, String>,
) -> bool {
    let all_any = |a: &str| {
        let a = super::kin::unwrap_ann(a, aliases);
        let args = a.split_once('<').and_then(|(_, r)| r.strip_suffix('>'));
        // an `any` argument has no comma inside, so a plain split
        // never makes a nested argument read as one
        args.is_some_and(|args| args.split(',').all(|x| x.trim() == kw::ANY))
    };
    matches!(ty, Type::Promise) && !ann.is_some_and(all_any)
}

/// Does one of `tys` hold one heap family ([`heap_tag`])?
pub(super) fn any_heap_slot(tys: &[Type]) -> bool {
    tys.iter().any(|&t| heap_tag(t).is_some())
}

/// The header tag every value of a slot holding one heap family
/// carries: the slot's unbox reads the cell as that family, so any
/// other argument, `undefined` among them, is the twin's to bind.
pub(super) fn heap_tag(ty: Type) -> Option<torajs_abi::Tag> {
    use torajs_abi::Tag as T;
    Some(match ty {
        Type::RegExp => T::RegExp,
        Type::Date => T::Date,
        Type::Symbol => T::Symbol,
        Type::Promise => T::Promise,
        Type::BigInt => T::BigInt,
        Type::WeakRef => T::WeakRef,
        Type::WeakMap => T::WeakMap,
        Type::WeakSet => T::WeakSet,
        Type::Map => T::Map,
        Type::Set => T::Set,
        Type::MapIter => T::MapIter,
        Type::ArrIter => T::ArrIter,
        _ => return None,
    })
}

/// The `AnySlotTag`s a scalar slot binds as they are, as a bit set
/// over the tag: an integer slot takes an int32, a `number` slot any
/// number or `undefined` (its slot keeps the undefined sentinel,
/// `__torajs_anyv_to_f64_slot`), a `boolean` slot a boolean, and a slot
/// with a literal default `undefined` as well (the default replaces
/// it). Every other argument is the all-`any` twin's to bind, and so
/// is a `number` slot's `undefined` when the body reads `arguments`
/// (`undef_misses`).
pub(super) fn scalar_tags(
    ty: Type,
    dflt: Option<&super::DfltLit>,
    undef_misses: bool,
) -> Option<i64> {
    use torajs_abi::AnySlotTag as T;
    let bit = |t: T| 1i64 << (t as i64);
    let kind = match ty {
        Type::I64 | Type::I32 => bit(T::I64),
        Type::F64 if undef_misses => bit(T::I64) | bit(T::F64),
        Type::F64 => bit(T::I64) | bit(T::F64) | bit(T::Undef),
        Type::Bool => bit(T::Bool),
        _ => return None,
    };
    Some(kind | if dflt.is_some() { bit(T::Undef) } else { 0 })
}

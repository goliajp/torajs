//! interim-shape-check: the check of an `any` value written into a
//! single-family heap slot (a `Map`, a `Date`, ...) before the slot
//! takes its bits as a cell. Delete this file, its declaration and its
//! inert-runtime entry once every such slot receives a value whose type
//! the checker already tracks, so that no slot of a heap type is handed
//! an `any` value any more.

use super::{cell_tag, reject};
use crate::nanbox::{AnyValue, is_cell, is_null, is_undefined};
use torajs_rc::Tag;

/// interim-shape-check: let `v` into a slot whose cells wear `tag` when
/// it is such a cell or a nullish spelling the slot takes; record a
/// TypeError for anything else. Stake-neutral: the caller's ownership
/// of `v` is the same either way.
///
/// # Safety
/// `site` is a live Str block with a one-byte-per-unit payload; a cell
/// payload of `v` is a live heap cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_interim_check_cell(v: AnyValue, tag: u16, site: *const u8) {
    if is_cell(v) && unsafe { cell_tag(v) } == tag {
        return;
    }
    unsafe { check_cell_slow(v, site) };
}

#[cold]
#[inline(never)]
unsafe fn check_cell_slow(v: AnyValue, site: *const u8) {
    // the slot's own spellings of nullish pass: the undefined and null
    // boxes, the bare 0 that IntToPtr turns into the null pointer, and
    // an undefined cell a slot already holds
    if is_undefined(v) || is_null(v) || v == 0 {
        return;
    }
    if is_cell(v) && unsafe { cell_tag(v) } == Tag::Undefined as u16 {
        return;
    }
    unsafe { reject(v, site) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nanbox::{VALUE_NULL, VALUE_UNDEFINED, box_int32, try_box_short_str};

    /// A heap header wearing `tag` at byte 4, as `cell_tag` reads it.
    #[repr(C, align(8))]
    struct FakeCell([u8; 16]);

    fn fake(tag: Tag) -> FakeCell {
        let mut c = FakeCell([0; 16]);
        c.0[4..6].copy_from_slice(&(tag as u16).to_ne_bytes());
        c
    }

    /// A Str block naming the slot, as the lowering interns it.
    fn site() -> Vec<u8> {
        let text = b"cannot store {} into `Map`";
        let mut s = vec![0u8; crate::STR_HDR_SIZE];
        s[crate::member_set::STR_LEN_OFF..crate::member_set::STR_LEN_OFF + 4]
            .copy_from_slice(&(text.len() as u32).to_ne_bytes());
        s.extend_from_slice(text);
        s
    }

    fn rejects(v: AnyValue) -> bool {
        let site = site();
        let before = crate::tests::type_errors();
        unsafe { __torajs_anyv_interim_check_cell(v, Tag::Map as u16, site.as_ptr()) };
        crate::tests::type_errors() != before
    }

    #[test]
    fn a_cell_of_the_slot_family_passes() {
        let mut m = fake(Tag::Map);
        assert!(!rejects(&mut m as *mut FakeCell as u64));
    }

    #[test]
    fn every_nullish_spelling_passes() {
        let mut u = fake(Tag::Undefined);
        assert!(!rejects(VALUE_UNDEFINED));
        assert!(!rejects(VALUE_NULL));
        assert!(!rejects(0));
        assert!(!rejects(&mut u as *mut FakeCell as u64));
    }

    #[test]
    fn a_value_of_another_kind_is_rejected() {
        let mut s = fake(Tag::Set);
        assert!(rejects(box_int32(5)));
        assert!(rejects(
            try_box_short_str(b"ab").expect("fits a short string")
        ));
        assert!(rejects(&mut s as *mut FakeCell as u64));
    }
}

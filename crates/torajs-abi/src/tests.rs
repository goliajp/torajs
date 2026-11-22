use super::*;
use crate::tag::TAG_SHARED_ARRAY_BUFFER;

#[test]
fn tag_discriminants_are_stable() {
    let tags = [
        Tag::Str,
        Tag::Obj,
        Tag::Arr,
        Tag::Closure,
        Tag::RegExp,
        Tag::Date,
        Tag::Reserved6,
        Tag::Symbol,
        Tag::Promise,
        Tag::Response,
        Tag::BigInt,
        Tag::WeakRef,
        Tag::WeakMap,
        Tag::WeakSet,
        Tag::DynObj,
        Tag::Map,
        Tag::MapIter,
        Tag::ArrIter,
        Tag::AccessorPair,
        Tag::Set,
        Tag::Undefined,
        Tag::NumberWrapper,
        Tag::StringWrapper,
        Tag::BooleanWrapper,
        Tag::SymbolWrapper,
        Tag::IterHelper,
        Tag::Proxy,
        Tag::ArrayBuffer,
        Tag::TypedArray,
        Tag::DataView,
        Tag::GlobalCell,
        Tag::FinalizationRegistry,
        Tag::AsyncFrame,
        Tag::Timeout,
        Tag::CaptureBox,
    ];
    for (i, t) in tags.iter().enumerate() {
        assert_eq!(*t as u16, i as u16, "{t:?}");
    }
}

#[test]
fn shared_array_buffer_tag_is_the_next_free_value() {
    assert_eq!(TAG_SHARED_ARRAY_BUFFER, 35);
    assert_eq!(TAG_SHARED_ARRAY_BUFFER, Tag::CaptureBox as u16 + 1);
}

/// No wildcard arm on purpose: a new `Tag` variant stops this from
/// compiling. A new type takes `36` onward, since `35` is
/// [`TAG_SHARED_ARRAY_BUFFER`]; SharedArrayBuffer itself becomes a
/// variant with that value and joins the arm list here.
#[test]
fn every_tag_variant_avoids_the_shared_array_buffer_tag() {
    for t in [Tag::Str, Tag::CaptureBox] {
        let n = match t {
            Tag::Str
            | Tag::Obj
            | Tag::Arr
            | Tag::Closure
            | Tag::RegExp
            | Tag::Date
            | Tag::Reserved6
            | Tag::Symbol
            | Tag::Promise
            | Tag::Response
            | Tag::BigInt
            | Tag::WeakRef
            | Tag::WeakMap
            | Tag::WeakSet
            | Tag::DynObj
            | Tag::Map
            | Tag::MapIter
            | Tag::ArrIter
            | Tag::AccessorPair
            | Tag::Set
            | Tag::Undefined
            | Tag::NumberWrapper
            | Tag::StringWrapper
            | Tag::BooleanWrapper
            | Tag::SymbolWrapper
            | Tag::IterHelper
            | Tag::Proxy
            | Tag::ArrayBuffer
            | Tag::TypedArray
            | Tag::DataView
            | Tag::GlobalCell
            | Tag::FinalizationRegistry
            | Tag::AsyncFrame
            | Tag::Timeout
            | Tag::CaptureBox => t as u16,
        };
        assert_ne!(n, TAG_SHARED_ARRAY_BUFFER, "{t:?}");
    }
}

#[test]
fn any_slot_tags_are_stable() {
    assert_eq!(AnySlotTag::Null as u64, 0);
    assert_eq!(AnySlotTag::Bool as u64, 1);
    assert_eq!(AnySlotTag::I64 as u64, 2);
    assert_eq!(AnySlotTag::F64 as u64, 3);
    assert_eq!(AnySlotTag::Heap as u64, 4);
    assert_eq!(AnySlotTag::Undef as u64, 5);
    assert_eq!(ANY_ACCESSOR_TAG, 6);
}

#[test]
fn header_field_offsets() {
    assert_eq!(HEADER_TAG_OFF, 4);
    assert_eq!(HEADER_FLAGS_OFF, 6);
}

#[test]
fn shared_flag_bits_and_colors() {
    assert_eq!(FLAG_SPLIT_BLOCK, 2);
    assert_eq!(FLAG_STATIC_LITERAL, 4);
    assert_eq!(FLAG_ARR_ANY, 8);
    assert_eq!(FLAG_FROZEN, 16);
    assert_eq!(FLAG_BUFFERED, 32);
    assert_eq!(COLOR_MASK, 0b0110_0000_0000_0000);
    assert_eq!(Color::Gray as u16, 1 << 13);
    assert_eq!(Color::White as u16, 0b11 << 13);
}

#[test]
fn tag_private_flags_avoid_shared_header_fields() {
    // the color field (bits 13-14) paints EVERY tag when the cycle
    // collector buffers a candidate — a tag-private flag placed there
    // reads back as set after a Purple paint (an Arr would look
    // length-locked, a Closure name/length-deleted). No flag,
    // tag-private or not, may overlap COLOR_MASK or FLAG_BUFFERED.
    let shared = COLOR_MASK | FLAG_BUFFERED;
    for f in [
        FLAG_SPLIT_BLOCK,
        FLAG_AB_IMMUTABLE,
        FLAG_VIEW_IMMUTABLE,
        FLAG_STATIC_LITERAL,
        FLAG_ARR_ANY,
        FLAG_FROZEN,
        FLAG_ERROR,
        FLAG_NON_EXTENSIBLE,
        FLAG_SEALED,
        FLAG_FN_NAME_DELETED,
        FLAG_FN_LENGTH_DELETED,
        FLAG_ARR_EXOTIC_INDEX,
        FLAG_ARR_LENGTH_RO,
        FLAG_ARR_SPARSE_TAIL,
        FLAG_ARR_ARGUMENTS,
        FLAG_CAPBOX_ANY,
        FLAG_CAPBOX_COPY,
        ARR_ELEM_KIND_MASK,
    ] {
        assert_eq!(f & shared, 0, "flag {f:#06x} overlaps color/buffered");
    }
    // Same-tag flags stay disjoint: Closure = tombstones;
    // Arr = elem-kind + exotic + length-RO + sparse-tail (+ ARR_ANY).
    assert_eq!(FLAG_FN_NAME_DELETED & FLAG_FN_LENGTH_DELETED, 0);
    let arr_flags = [
        FLAG_ARR_ANY,
        ARR_ELEM_KIND_MASK,
        FLAG_ARR_EXOTIC_INDEX,
        FLAG_ARR_LENGTH_RO,
        FLAG_ARR_SPARSE_TAIL,
    ];
    // ARGUMENTS shares bit 11 with the kind field by the same design
    // as HOLEY (Any cells only); it must still miss every other Arr
    // flag, HOLEY included.
    for a in arr_flags.iter().filter(|a| **a != ARR_ELEM_KIND_MASK) {
        assert_eq!(
            a & FLAG_ARR_ARGUMENTS,
            0,
            "Arr flag {a:#06x} overlaps ARGUMENTS"
        );
    }
    assert_eq!(FLAG_ARR_ARGUMENTS & FLAG_ARR_ANY_HOLEY, 0);
    assert_eq!(FLAG_ARR_ARGUMENTS & FLAG_SPLIT_BLOCK, 0);
    for (i, a) in arr_flags.iter().enumerate() {
        // HOLEY shares bit 10 with the kind field BY DESIGN (a kind is
        // only ever set on a typed cell, HOLEY only on an Any cell),
        // so it is checked against the other Arr flags separately.
        if *a != ARR_ELEM_KIND_MASK {
            assert_eq!(
                a & FLAG_ARR_ANY_HOLEY,
                0,
                "Arr flag {a:#06x} overlaps HOLEY"
            );
        }
        for b in &arr_flags[i + 1..] {
            assert_eq!(a & b, 0, "Arr flags {a:#06x} / {b:#06x} overlap");
        }
    }
}

#[test]
fn header_methods_touch_only_their_bits() {
    let mut h = HeapHeader::new(Tag::Obj);
    assert_eq!((h.refcount, h.type_tag, h.flags), (1, 1, 0));
    h.flags = FLAG_FROZEN | FLAG_STATIC_LITERAL;
    h.set_buffered(true);
    assert!(h.is_buffered() && h.is_frozen() && h.is_static_literal());
    h.set_color(Color::Purple);
    assert_eq!(h.flags & COLOR_MASK, Color::Purple as u16);
    h.set_buffered(false);
    assert_eq!(
        h.flags,
        FLAG_FROZEN | FLAG_STATIC_LITERAL | Color::Purple as u16
    );
    h.set_tag(Tag::Promise);
    assert_eq!(h.type_tag, 8);
    h.flags = (ARR_KIND_F64 << ARR_ELEM_KIND_SHIFT) | FLAG_SPLIT_BLOCK;
    assert_eq!(h.arr_elem_kind(), ARR_KIND_F64);
    assert!(h.is_split_block() && !h.is_arr_any());
}

#[test]
fn nanbox_sentinels_and_predicates() {
    use nanbox::*;
    assert_eq!(VALUE_NULL, 0x02);
    assert_eq!(VALUE_UNDEFINED, 0x0A);
    assert_eq!(VALUE_FALSE, 0x06);
    assert_eq!(VALUE_TRUE, 0x07);
    assert!(is_cell(0x1000) && !is_cell(0) && !is_cell(VALUE_NULL));
    assert!(!is_cell(try_box_short_str(b"a").unwrap()));
    assert!(is_bool(box_bool(true)) && as_bool(box_bool(true)));
    assert_eq!(as_int32(box_int32(-7)), -7);
    assert!(is_int32(box_int32(-7)));
}

#[test]
fn box_double_canonicalizes_colliding_nans() {
    use nanbox::*;
    assert_eq!(as_double(box_double(1.5)), 1.5);
    for top in [0xFFF7u64, 0xFFF9, 0xFFFA, 0xFFFB, 0xFFFF] {
        let v = box_double(f64::from_bits(top << 48 | 1));
        assert!(is_double(v));
        assert!(as_double(v).is_nan());
    }
}

#[test]
fn box_i64_picks_int32_when_it_fits() {
    use nanbox::*;
    assert_eq!(box_i64(i32::MAX as i64), box_int32(i32::MAX));
    assert_eq!(box_i64(i32::MIN as i64), box_int32(i32::MIN));
    assert_eq!(box_i64(1 << 40), box_double((1i64 << 40) as f64));
    assert_eq!(
        box_i64(i32::MIN as i64 - 1),
        box_double(i32::MIN as f64 - 1.0)
    );
}

#[test]
fn short_str_round_trip() {
    use nanbox::*;
    let v = try_box_short_str(b"abc").unwrap();
    assert!(is_short_str(v));
    assert_eq!(short_str_len(v), 3);
    assert_eq!(short_str_bytes(v), *b"abc\0\0");
    assert_eq!(try_box_short_str(b"abcdef"), None);
}

#[test]
fn bucket_for_matches_a_linear_scan() {
    for size in 0..=tlab::MAX_SMALL + 1 {
        let scan = tlab::SIZE_CLASSES.iter().position(|&c| c >= size);
        assert_eq!(tlab::bucket_for(size), scan, "size {size}");
    }
}

#[test]
fn arr_offsets() {
    assert_eq!(arr::ARR_LEN_OFF, 8);
    assert_eq!(arr::ARR_CAP_OFF, 16);
    assert_eq!(arr::ARR_HEAD_OFF, 20);
    assert_eq!(arr::ARR_DATA_PTR_OFF, 32);
    assert_eq!(arr::ARR_CELL_SIZE, 40);
}

#[test]
fn substr_flag_mask() {
    assert_eq!(crate::str::FLAG_SUBSTR_ANY, 0x0401);
}

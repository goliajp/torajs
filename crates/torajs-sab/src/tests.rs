use super::*;

// the refcount release links against the weak-reference hook
#[unsafe(no_mangle)]
extern "C" fn __torajs_weakref_target_dying(_target: *mut c_void) {}

/// `[byteLength, growable, maxByteLength]`.
fn desc(cell: *mut c_void) -> (i64, bool, i64) {
    unsafe { (byte_len(cell), growable(cell), max_byte_len(cell)) }
}

fn bytes(cell: *mut c_void) -> Vec<u8> {
    let span = unsafe { shared_span(cell) };
    let mut out = vec![0xFFu8; span.bytes.len()];
    unsafe { span.bytes.copy_out(0, &mut out, Width::W1) };
    assert_eq!(span.len as usize, out.len());
    out
}

fn fill(cell: *mut c_void, from: &[u8]) {
    unsafe { shared_span(cell).bytes.copy_in(0, from, Width::W1) };
}

fn refcount(cell: *mut c_void) -> u32 {
    unsafe { (*(cell as *const HeapHeader)).refcount }
}

#[test]
fn fixed_buffers_start_zeroed() {
    for (len, want) in [(0, (0, false, 0)), (8, (8, false, 8))] {
        let c = allocate(len, NOT_GROWABLE);
        assert!(unsafe { is_sharedarraybuffer(c) });
        assert_eq!(refcount(c), 1);
        assert_eq!(desc(c), want);
        assert_eq!(bytes(c), vec![0; len as usize]);
        unsafe { release(c) };
    }
}

#[test]
fn growable_buffers_report_their_maximum() {
    for (len, max, want) in [
        (8, 16, (8, true, 16)),
        (0, 0, (0, true, 0)),
        (8, 8, (8, true, 8)),
        (1, 65537, (1, true, 65537)),
    ] {
        let c = allocate(len, max);
        assert_eq!(desc(c), want);
        assert_eq!(bytes(c), vec![0; len as usize]);
        unsafe { release(c) };
    }
}

#[test]
fn growing_past_the_commit_granule_keeps_the_data_in_place() {
    let c = allocate(1, 65537);
    fill(c, &[3]);
    assert_eq!(unsafe { grow(c, 65537) }, Ok(()));
    let b = bytes(c);
    assert_eq!((b.len(), b[0], b[65536]), (65537, 3, 0));
    unsafe { release(c) };
}

#[test]
fn grow_within_the_maximum() {
    for (to, want) in [
        (12, (12, true, 16)),
        (8, (8, true, 16)),
        (16, (16, true, 16)),
    ] {
        let c = allocate(8, 16);
        assert_eq!(unsafe { grow(c, to) }, Ok(()), "grow {to}");
        assert_eq!(desc(c), want);
        unsafe { release(c) };
    }
}

#[test]
fn grow_keeps_the_bytes_and_zeroes_the_new_ones() {
    let c = allocate(8, 16);
    fill(c, &[7, 0, 0, 0, 0, 0, 0, 9]);
    assert_eq!(unsafe { grow(c, 16) }, Ok(()));
    let b = bytes(c);
    assert_eq!(
        [
            b.len(),
            b[0] as usize,
            b[7] as usize,
            b[8] as usize,
            b[15] as usize
        ],
        [16, 7, 9, 0, 0]
    );
    unsafe { release(c) };
}

#[test]
fn grow_outside_the_range_is_a_range_fault() {
    let c = allocate(8, 16);
    for to in [17, 4, 0, 99, 1] {
        assert_eq!(unsafe { grow(c, to) }, Err(GrowFault::Range), "grow {to}");
        assert_eq!(desc(c), (8, true, 16));
    }
    unsafe { release(c) };
}

#[test]
fn a_fixed_buffer_never_grows() {
    let c = allocate(8, NOT_GROWABLE);
    for to in [8, 9, 1] {
        assert_eq!(
            unsafe { grow(c, to) },
            Err(GrowFault::NotGrowable),
            "grow {to}"
        );
        assert_eq!(desc(c), (8, false, 8));
    }
    unsafe { release(c) };
}

#[test]
fn slice_copies_the_range_into_a_fixed_buffer() {
    let src: Vec<u8> = (10..18).collect();
    for (first, len) in [
        (0, 8),
        (2, 6),
        (2, 3),
        (5, 3),
        (5, 2),
        (1, 5),
        (0, 3),
        (5, 0),
        (8, 0),
    ] {
        let c = allocate(8, 16);
        fill(c, &src);
        let r = unsafe { slice(c, first, len) };
        assert!(unsafe { is_sharedarraybuffer(r) });
        assert_eq!(desc(r), (len, false, len), "slice {first},{len}");
        let (f, l) = (first as usize, len as usize);
        assert_eq!(bytes(r), src[f..f + l], "slice {first},{len}");
        unsafe {
            release(r);
            release(c);
        }
    }
}

#[test]
fn a_slice_is_independent_of_its_source() {
    let c = allocate(8, 16);
    fill(c, &[10, 11, 12, 13, 14, 15, 16, 17]);
    let r = unsafe { slice(c, 0, 2) };
    fill(r, &[99]);
    assert_eq!((bytes(c)[0], bytes(r)[0]), (10, 99));
    unsafe {
        release(r);
        release(c);
    }
}

#[test]
fn two_cells_over_one_block_see_each_other() {
    let a = allocate(8, 16);
    let block =
        unsafe { SharedBlock::borrow_raw(*((a as *mut u8).add(BLOCK_OFF) as *const *mut u8)) };
    let held = unsafe { SharedBlock::from_raw(*((a as *mut u8).add(BLOCK_OFF) as *const *mut u8)) };
    let b = adopt(held.clone());
    core::mem::forget(held);
    assert_eq!(block.byte_len(), 8);
    fill(a, &[5]);
    assert_eq!(unsafe { grow(a, 12) }, Ok(()));
    assert_eq!(desc(b), (12, true, 16));
    assert_eq!(bytes(b)[0], 5);
    assert_eq!(unsafe { grow(b, 16) }, Ok(()));
    assert_eq!((desc(a).0, desc(b).0), (16, 16));
    unsafe {
        release(a);
        release(b);
    }
}

#[test]
fn release_frees_only_with_the_last_reference() {
    let c = allocate(8, NOT_GROWABLE);
    let raw = unsafe { *((c as *mut u8).add(BLOCK_OFF) as *const *mut u8) };
    let kept = unsafe { SharedBlock::borrow_raw(raw) };
    // a second count, so the block outlives the cell
    let cells_count = unsafe { SharedBlock::from_raw(raw) };
    let extra = cells_count.clone();
    core::mem::forget(cells_count);
    unsafe { torajs_rc::__torajs_rc_inc(c) };
    assert_eq!(refcount(c), 2);
    unsafe { release(c) };
    assert_eq!(refcount(c), 1);
    assert_eq!(desc(c), (8, false, 8));
    unsafe { release(c) };
    // the cell gave back its count; the block is still readable and
    // writable through the extra one
    let data = extra.as_ref().bytes();
    unsafe { data.store(7, Width::W1, 42) };
    assert_eq!(unsafe { data.load(7, Width::W1) }, 42);
    assert_eq!(kept.byte_len(), 8);
    drop(extra);
}

#[test]
fn the_props_slot_starts_null() {
    let c = allocate(0, NOT_GROWABLE);
    assert!(unsafe { (*((c as *mut u8).add(PROPS_OFF) as *const *mut u8)).is_null() });
    unsafe { release(c) };
}

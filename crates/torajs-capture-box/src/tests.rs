use super::*;

use std::cell::RefCell;

thread_local! {
    /// What the stand-ins below were handed, in order.
    static SEEN: RefCell<Vec<(&'static str, u64)>> = const { RefCell::new(Vec::new()) };
    /// The blocks the sized free was handed, with their sizes.
    static FREED: RefCell<Vec<(u64, usize)>> = const { RefCell::new(Vec::new()) };
}

fn freed() -> Vec<(u64, usize)> {
    FREED.with(|s| s.borrow_mut().drain(..).collect())
}

fn seen() -> Vec<(&'static str, u64)> {
    SEEN.with(|s| s.borrow_mut().drain(..).collect())
}

fn note(what: &'static str, v: u64) {
    SEEN.with(|s| s.borrow_mut().push((what, v)));
}

// Test-binary stand-ins for the runtime providers (torajs-value-drop,
// torajs-anyvalue, torajs-cycle, torajs-mmalloc), which unit-test
// binaries don't link.
#[unsafe(no_mangle)]
extern "C" fn __torajs_value_drop_heap(p: *mut c_void) {
    note("heap", p as u64);
}

#[unsafe(no_mangle)]
extern "C" fn __torajs_anyv_rc_dec(v: u64) {
    note("any", v);
}

/// Marks the box buffered, the way the collector's buffer does for a
/// walkable cell.
#[unsafe(no_mangle)]
extern "C" fn __torajs_cycle_buffer(p: *mut c_void) {
    note("buffer", p as u64);
    unsafe { (*(p as *mut HeapHeader)).flags |= FLAG_BUFFERED };
}

/// The sized allocator, over the global one.
#[unsafe(no_mangle)]
extern "C" fn __torajs_malloc(size: usize) -> *mut c_void {
    unsafe { std::alloc::alloc(std::alloc::Layout::from_size_align(size, 8).unwrap()) }.cast()
}

#[unsafe(no_mangle)]
extern "C" fn __torajs_free(p: *mut c_void, size: usize) {
    FREED.with(|s| s.borrow_mut().push((p as u64, size)));
    let layout = std::alloc::Layout::from_size_align(size, 8).unwrap();
    unsafe { std::alloc::dealloc(p.cast(), layout) };
}

fn hdr(slot: *mut c_void) -> HeapHeader {
    unsafe { header(slot).read() }
}

#[test]
fn the_header_names_the_tag_the_kind_and_one_reference() {
    for (slot, kind) in [
        (__torajs_capture_box_alloc(0), 0),
        (__torajs_capture_box_alloc_any(0), FLAG_CAPBOX_ANY),
        (__torajs_capture_box_alloc_copy(7), FLAG_CAPBOX_COPY),
    ] {
        let h = hdr(slot);
        assert_eq!(h.type_tag, Tag::CaptureBox as u16);
        assert_eq!((h.refcount, h.flags), (1, kind));
        assert_eq!(slot as usize % 8, 0);
        unsafe { __torajs_capture_box_drop(slot) };
    }
    seen();
}

#[test]
fn the_value_word_follows_the_header() {
    let slot = __torajs_capture_box_alloc_copy(0x12_3456_789a);
    assert_eq!(unsafe { *(slot as *const i64) }, 0x12_3456_789a);
    assert_eq!(slot as usize - unsafe { header(slot) } as usize, 8);
    unsafe { __torajs_capture_box_drop(slot) };
}

#[test]
fn a_copy_box_is_never_offered_and_releases_nothing() {
    let slot = __torajs_capture_box_alloc_copy(42);
    unsafe { __torajs_capture_box_inc(slot) };
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(hdr(slot).refcount, 1);
    assert_eq!(unsafe { *(slot as *const i64) }, 42);
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(seen(), []);
}

#[test]
fn a_surviving_heap_box_offers_itself_not_its_payload() {
    let slot = __torajs_capture_box_alloc(0x1000);
    unsafe { __torajs_capture_box_inc(slot) };
    unsafe { __torajs_capture_box_drop(slot) };
    let base = unsafe { header(slot) } as u64;
    assert_eq!(seen(), [("buffer", base)]);
    // the last reference of a buffered box releases the payload and
    // leaves the block black at rc 0 for the collector
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(seen(), [("heap", 0x1000)]);
    // and leaves no edge for the collector's walk to follow
    assert_eq!(unsafe { *(slot as *const u64) }, 0);
    let h = hdr(slot);
    assert_eq!(h.refcount, 0);
    assert_eq!(h.flags & COLOR_MASK, 0);
    assert_ne!(h.flags & FLAG_BUFFERED, 0);
    unsafe { __torajs_free(header(slot) as *mut c_void, BOX_SIZE) };
}

#[test]
fn an_any_box_releases_its_payload_through_the_nan_box_dec() {
    let slot = __torajs_capture_box_alloc_any(0x2000);
    unsafe { __torajs_capture_box_inc(slot) };
    unsafe { __torajs_capture_box_drop(slot) };
    seen();
    let base = unsafe { header(slot) };
    unsafe { (*base).flags &= !FLAG_BUFFERED };
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(seen(), [("any", 0x2000)]);
}

#[test]
fn the_universal_drop_entry_releases_by_the_kind_in_the_flags() {
    let slot = __torajs_capture_box_alloc_copy(0);
    unsafe { __torajs_capture_box_retype(slot, 0) };
    unsafe { *(slot as *mut u64) = 0x3000 };
    unsafe { __torajs_capture_box_release(header(slot) as *mut c_void) };
    assert_eq!(seen(), [("heap", 0x3000)]);
}

#[test]
fn retype_touches_only_the_kind_bits() {
    let slot = __torajs_capture_box_alloc_copy(0);
    let h = unsafe { header(slot) };
    unsafe { (*h).flags |= FLAG_BUFFERED };
    unsafe { __torajs_capture_box_retype(slot, FLAG_CAPBOX_COPY as i64) };
    assert_eq!(hdr(slot).flags, FLAG_BUFFERED | FLAG_CAPBOX_COPY);
    unsafe { (*h).flags &= !FLAG_BUFFERED };
    unsafe { __torajs_capture_box_drop(slot) };
}

#[test]
fn null_inputs_no_op() {
    unsafe {
        __torajs_capture_box_inc(core::ptr::null_mut());
        __torajs_capture_box_drop(core::ptr::null_mut());
    }
    assert_eq!(seen(), []);
}

#[test]
fn a_box_opened_ahead_and_written_before_the_declaration_retypes_over_it() {
    // a closure stored a cell before the declaration ran: the Copy box
    // owns nothing through it, so the retype and the store overwrite it
    let slot = __torajs_capture_box_alloc_copy(0);
    unsafe { *(slot as *mut u64) = 0x4000 };
    unsafe { __torajs_capture_box_retype(slot, FLAG_CAPBOX_ANY as i64) };
    unsafe { *(slot as *mut u64) = 0x5000 };
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(seen(), [("any", 0x5000)]);
}

#[test]
fn the_last_release_of_a_copy_box_frees_it_without_reading_the_payload() {
    let slot = __torajs_capture_box_alloc_copy(0x6000);
    unsafe { __torajs_capture_box_drop(slot) };
    assert_eq!(seen(), []);
}

#[test]
fn the_copy_release_counts_down_then_frees_the_block_and_nothing_else() {
    let slot = __torajs_capture_box_alloc_copy(0x7000);
    let base = unsafe { header(slot) } as u64;
    unsafe { __torajs_capture_box_inc(slot) };
    freed();
    unsafe { __torajs_capture_box_release_copy(slot) };
    assert_eq!(hdr(slot).refcount, 1);
    assert_eq!(unsafe { *(slot as *const i64) }, 0x7000);
    assert_eq!(freed(), []);
    unsafe { __torajs_capture_box_release_copy(slot) };
    assert_eq!(freed(), [(base, BOX_SIZE)]);
    assert_eq!(seen(), []);
}

#[test]
fn the_copy_release_of_null_is_a_no_op() {
    freed();
    unsafe { __torajs_capture_box_release_copy(core::ptr::null_mut()) };
    assert_eq!((seen(), freed()), (vec![], vec![]));
}

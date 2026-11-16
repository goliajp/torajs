# Changelog

All notable changes to `torajs-capture-box` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- The box carries the universal 8-byte heap header (`u32` refcount,
  `Tag::CaptureBox`, payload kind in the flags) in place of the `u64`
  refcount; the block is still 16 bytes and the value word still at
  `base + 8`.
- `__torajs_capture_box_drop` releases a box of any payload kind,
  reading the kind from the header. A release that leaves the count
  positive offers a box that can hold a cell to the cycle collector's
  root buffer; a box that dies while buffered is parked for it.
- A box is a block of the sized allocator (`__torajs_malloc(16)`,
  freed with `__torajs_free(p, 16)`) instead of the global allocator,
  so compiled code can free a box it knows holds a Copy payload
  without calling in here.

### Added

- `__torajs_capture_box_alloc_any` and `__torajs_capture_box_alloc_copy`:
  allocation entries for a NaN-boxed and a scalar payload.
- `__torajs_capture_box_retype(slot, kind)`: settles the payload kind
  of a box opened before its binding had a value.
- `__torajs_capture_box_release(base)`: the universal drop's entry for
  the tag, taking the header address.
- `__torajs_capture_box_release_copy(slot)`: releases a box the
  compiler knows holds a Copy payload, the count's decrement and the
  sized free only, so a program whose boxes all hold Copy payloads
  links none of the payload release.
- `__torajs_capture_box_release_held_impl(base)`: the release past the
  Copy test, which the crate reaches through the extern seam
  `__torajs_capture_box_release_held`. The embedding defines the seam
  (forwarding to the impl), so a link can replace it in a program none
  of whose boxes can hold a cell.

### Removed

- The two kind-specific drop entries; `__torajs_capture_box_drop`
  covers every kind.
- The at-zero free of a box nothing took a reference to: the count
  starts at 1.

## [0.1.0] - 2026-05-24

### Added

- Initial release.
- `__torajs_capture_box_alloc(init_value: i64) -> *mut c_void` —
  allocates 16 bytes (8-byte aligned), writes `init_value` at the
  value slot (`base + 8`), returns the value-slot pointer.
- `__torajs_capture_box_inc(slot: *mut c_void)` — increments the
  refcount at `slot - 8`. Null-tolerant (no-op on null input).
- `__torajs_capture_box_drop(slot: *mut c_void)` — decrements the
  refcount; frees the underlying allocation when it hits zero.
  Defensive at-zero free covers the "heap-promoted but never
  captured" edge case. Null-tolerant.

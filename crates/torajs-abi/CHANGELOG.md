# Changelog

All notable changes to `torajs-abi` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).
Before 1.0 no compatibility is promised between minor versions; `Tag`
and `Color` in particular may gain variants.

## [Unreleased]

### Added

- `HeapHeader`, `HEAP_HEADER_SIZE`, `Tag`, `AnySlotTag`, `Color` and the
  header flag constants.
- `nanbox`: the value encoding constants, predicates and encoders
  (`box_double`, `box_i64`, `box_int32`, `box_bool`, short strings).
- `str`, `arr`, `dynobj`, `promise`: cell field offsets and flag bits.
- `tlab`: small size classes, `bucket_for`, and the thread-local cache
  row geometry.
- `HEADER_TAG_OFF`, `HEADER_FLAGS_OFF`: the header field offsets.
- `ANY_ACCESSOR_TAG`: the tag word a property lookup answers for an
  accessor property.
- `str::FLAG_SUBSTR_ANY`: either substring representation bit.
- `F64_UNDEF_SENTINEL_BITS`: the `f64` bits an unboxed `number` slot
  holds for `undefined`.
- `closure`, `obj`, `wrapper`: field offsets of the closure, object and
  primitive wrapper cells.
- `tag::TAG_SHARED_ARRAY_BUFFER`: the heap tag `35` of a
  SharedArrayBuffer cell, reserved ahead of its `Tag` variant.

# torajs-capture-box

[![Crates.io](https://img.shields.io/crates/v/torajs-capture-box?style=flat-square&logo=rust)](https://crates.io/crates/torajs-capture-box)
[![docs.rs](https://img.shields.io/docsrs/torajs-capture-box?style=flat-square&logo=docs.rs)](https://docs.rs/torajs-capture-box)
[![License](https://img.shields.io/crates/l/torajs-capture-box?style=flat-square)](#license)
[![Downloads](https://img.shields.io/crates/d/torajs-capture-box?style=flat-square)](https://crates.io/crates/torajs-capture-box)

Refcounted 16-byte heap box for a binding that a closure captures and
something writes — designed for an AOT compiler's closure runtime,
where every closure that captures the binding, and the frame that
declared it, must share one live slot.

## Layout (16 bytes total)

```text
  base + 0  : universal heap header — refcount u32, type tag u16
              (CaptureBox), flags u16 (payload kind)
  base + 8  : the value word
```

The API takes a pointer to `base + 8` (the value word). Callers treat
it as `*mut i64` for their loads and stores; the reference counting
steps back to the header inside the helpers.

The flags say what the value word holds: a heap pointer (no kind
bit), a NaN-boxed dynamic value (`FLAG_CAPBOX_ANY`) or a plain scalar
(`FLAG_CAPBOX_COPY`). Each kind has its own allocation entry
(`alloc`, `alloc_any`, `alloc_copy`); one `drop` releases a reference
to any of them, and the last reference releases the payload by the
kind the flags record. A box opened before the binding it holds has a
value starts as a Copy box, and `retype` sets its kind right before
the first value is stored. A box whose payload can hold a heap cell
is a node in the cycle collector's graph: holders report an edge to
the box, the box one edge to its payload.

A release of such a box goes on past the Copy test through the extern
symbol `__torajs_capture_box_release_held`, which the embedding
defines to forward to `__torajs_capture_box_release_held_impl`. The
indirection lets a link that knows every box of a program is a Copy
box leave out the payload releases and the collector.

## Quick start

```rust,ignore
use torajs_capture_box::{
    __torajs_capture_box_alloc_copy, __torajs_capture_box_drop, __torajs_capture_box_inc,
};

// A box holding 42; the declaring frame owns the first reference.
let slot = __torajs_capture_box_alloc_copy(42);
assert_eq!(unsafe { *(slot as *const i64) }, 42);

unsafe {
    // each closure construction that captures the slot takes one more
    __torajs_capture_box_inc(slot);
    // the closure's env drop, then the frame's scope exit
    __torajs_capture_box_drop(slot);
    __torajs_capture_box_drop(slot);
}
```

## What it does NOT do

- **No multi-threading.** The refcount is a plain `u32` write, like
  every other heap header in the runtime today.
- **No type erasure across boxes.** The value word is always
  `i64`-shaped: the caller widens, narrows or casts.

## License

Dual-licensed under either of

- Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

[torajs]: https://torajs.com

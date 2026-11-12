//! ArrayBuffer / TypedArray / DataView substrate
//! (RFC 20260823-typedarray-substrate).
//!
//! The byte store is §25.1's ArrayBuffer; everything else in this
//! crate is a *view* onto one. Two states the layout names outright,
//! because the spec names them and a side flag would drift:
//!
//! - **detached** is `data == null` (§25.1.3.3 DetachArrayBuffer sets
//!   `[[ArrayBufferData]]` to null and there is nothing else to read);
//! - **not resizable** is `max_byte_len == -1`, i.e. the object has no
//!   `[[ArrayBufferMaxByteLength]]` at all. Absent is a real state and
//!   is not the same as a maximum of zero.
//!
//! A resizable buffer allocates its **maximum** up front and moves
//! only `byte_len` on `resize`. That keeps every live view's data
//! pointer valid across a resize, which is what makes §10.4.5's
//! "re-derive the length on every access" cheap enough to actually do
//! on every access.

pub mod arraybuffer;
pub mod arraybuffer_alloc;
pub mod arraybuffer_immutable;
pub mod arraybuffer_ops;
pub mod arraybuffer_print;
pub mod arraybuffer_slice;
pub mod base64_ffi;
pub mod binary16;
pub mod crypto;
pub mod dataview;
pub mod dataview_ops;
pub mod dataview_print;
pub mod typedarray;
pub mod typedarray_ctor;
pub mod typedarray_elem;
pub mod typedarray_from;
pub mod typedarray_inplace;
pub mod typedarray_print;
pub mod typedarray_props;
pub mod typedarray_search;
pub mod typedarray_set;
pub mod typedarray_slice;
pub mod typedarray_span;
pub mod typedarray_subclass;
pub mod uint8array_codec;
pub mod uint8array_convert;
pub mod view_extent;
pub mod wrapper_data;

//! The buffer kernels' guarded stubs: every torajs-buffer entry another
//! runtime crate calls by name (the any lane's buffer branches, the
//! meta and define faces, the array iterator, the blob printer, the
//! value drop), each shadowed while the one allocation entry's text is
//! dead. A typed array or a DataView needs a buffer first, so with
//! that entry dead no buffer-family cell exists and none of these is
//! entered; the dispatch judgment offers the batch only when the
//! program's own code has no road to a buffer through a stubbed
//! kernel ([`crate::cmd_build_dispatch_judge_buffer_world`]).
//!
//! Not stubbed: the three brand predicates (`ArrayBuffer.isView`, the
//! kind and Uint8Array tests), which every caller asks of any value
//! and which answer no for each one outside the world; a rejecting
//! stub there would throw where the spec answers false.

use std::sync::Arc;

use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{Guard, GuardedStub, StubCode};
use torajs_unit_build::back::glue::Glue;

use crate::cmd_build_dispatch_stubs::is_printer_sym;

/// The one writer of `Tag::ArrayBuffer`.
const ALLOCATE: MachoName = MachoName::literal("___torajs_arraybuffer_allocate");

/// (kernel, answers an integer): an integer answer lands on the NULL
/// pad, so the caller reads 0 with the TypeError pending; the others
/// read `undefined`.
use torajs_link::symbol::{MachoName, StandIn, c_symbol_static, stand_in};

const BUFFER_STUBS: [(StandIn, bool); 51] = [
    (StandIn::__torajs_arraybuffer_byte_length, true),
    (StandIn::__torajs_arraybuffer_create, false),
    (StandIn::__torajs_arraybuffer_detached, true),
    (StandIn::__torajs_arraybuffer_drop, false),
    (StandIn::__torajs_arraybuffer_immutable, true),
    (StandIn::__torajs_arraybuffer_max_byte_length, true),
    (StandIn::__torajs_arraybuffer_print, false),
    (StandIn::__torajs_arraybuffer_resizable, true),
    (StandIn::__torajs_arraybuffer_resize, false),
    (StandIn::__torajs_arraybuffer_slice, false),
    (StandIn::__torajs_arraybuffer_slice_to_immutable, false),
    (StandIn::__torajs_arraybuffer_transfer, false),
    (StandIn::__torajs_dataview_buffer, false),
    (StandIn::__torajs_dataview_byte_length, true),
    (StandIn::__torajs_dataview_byte_offset, true),
    (StandIn::__torajs_dataview_create, false),
    (StandIn::__torajs_dataview_drop, false),
    (StandIn::__torajs_dataview_get, false),
    (StandIn::__torajs_dataview_print, false),
    (StandIn::__torajs_dataview_set, false),
    (StandIn::__torajs_typedarray_at, false),
    (StandIn::__torajs_typedarray_buffer, false),
    (StandIn::__torajs_typedarray_byte_length, true),
    (StandIn::__torajs_typedarray_byte_offset, true),
    (StandIn::__torajs_typedarray_bytes_per_element, true),
    (StandIn::__torajs_typedarray_copy_within, false),
    (StandIn::__torajs_typedarray_create, false),
    (StandIn::__torajs_typedarray_create_same_type, false),
    (StandIn::__torajs_typedarray_drop, false),
    (StandIn::__torajs_typedarray_fill, false),
    (StandIn::__torajs_typedarray_includes, false),
    (StandIn::__torajs_typedarray_index_get, false),
    // answers an f64 in d0, which this pad does not set: like every
    // stub here it is entered only by a buffer cell, which cannot exist
    (StandIn::__torajs_typedarray_index_of, false),
    (StandIn::__torajs_typedarray_index_set, true),
    (StandIn::__torajs_typedarray_is_immutable, true),
    (StandIn::__torajs_typedarray_kind, true),
    // an f64, as `index_of`
    (StandIn::__torajs_typedarray_last_index_of, false),
    (StandIn::__torajs_typedarray_length, true),
    (StandIn::__torajs_typedarray_print, false),
    (StandIn::__torajs_typedarray_reverse, false),
    (StandIn::__torajs_typedarray_set, false),
    (StandIn::__torajs_typedarray_slice, false),
    (StandIn::__torajs_typedarray_subarray, false),
    (StandIn::__torajs_typedarray_to_reversed, false),
    (StandIn::__torajs_typedarray_validate, true),
    (StandIn::__torajs_typedarray_validate_write, true),
    (StandIn::__torajs_typedarray_with, false),
    (StandIn::__torajs_uint8array_set_from_base64, false),
    (StandIn::__torajs_uint8array_set_from_hex, false),
    (StandIn::__torajs_uint8array_to_base64, false),
    (StandIn::__torajs_uint8array_to_hex, false),
];

/// The batch for the format whose C symbols carry `p`. They reuse id
/// 66, which reads the fallback subject: a subject of their own would
/// grow the reject pad every program links. With `printers` the
/// dispatch stubs already define the three print kernels (a family
/// printer each), so the batch leaves them out. The batch shares its
/// guard and its two bodies (an integer answer and the other).
pub(crate) fn buffer_stubs<F: ObjectFormat, I: Glue>(printers: bool) -> Vec<GuardedStub> {
    let guard = Arc::new(Guard::Symbols(vec![c_symbol_static::<F>(ALLOCATE)]));
    let body = |int: bool| {
        let (bytes, relocs) = torajs_unit_build::back::reject_stub::reject_stub_in::<F, I>(66, int);
        Arc::new(StubCode {
            bytes,
            relocs,
            frame: I::REJECT_FRAME,
        })
    };
    let bodies = [body(false), body(true)];
    BUFFER_STUBS
        .iter()
        .filter(|(sym, _)| !(printers && is_printer_sym(sym.c_name())))
        .map(|&(sym, int)| GuardedStub {
            sym: stand_in::<F>(sym),
            code: bodies[usize::from(int)].clone(),
            guard: guard.clone(),
        })
        .collect()
}

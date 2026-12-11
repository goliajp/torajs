//! The symbol-guarded stub table of [`super`], moved out of it whole.

/// The typed kernels' link-judged slow paths: (shadowed seam, writer
/// entries whose text liveness un-assumes the stub, landing-pad fam
/// id). The join seam's enabler is the exotic-flag writer; the
/// species probe's enablers are the two props-bag creators.
use torajs_link::symbol::StandIn;

pub(super) const SYMBOL_STUBS: [(StandIn, &[&str], u32); 38] = [
    (
        StandIn::__torajs_arr_join_exotic,
        &["___torajs_arr_flag_exotic"],
        40,
    ),
    (StandIn::__torajs_arr_species_guard_slow, &BAG_WRITERS, 41),
    // the scalar-array drop's two legs (r500 A4'): a props bag to
    // release — same enablers as the species probe — and a subclass
    // envelope to unwind — only `__torajs_arr_subclass_alloc` sets
    // FLAG_SUBCLASSED on an array.
    (StandIn::__torajs_arr_drop_props_slow, &BAG_WRITERS, 42),
    (
        StandIn::__torajs_arr_drop_subclass_slow,
        &["___torajs_arr_subclass_alloc"],
        43,
    ),
    // the closure env-drop's props leg (A5): a bag to release — only
    // `__torajs_closure_props_attach` gives a user closure one.
    (
        StandIn::__torajs_closure_drop_props_slow,
        &["___torajs_closure_props_attach"],
        44,
    ),
    // the uncaught reporter's Error-instance rendering (A6): FLAG_
    // ERROR is set only by Error-derived `__new_<C>` factories, and
    // every such class registers itself through
    // `__torajs_register_native_error` in the program prologue — the
    // runtime's own raisers go through those registered factories
    // and fall back to a bare Str when none is registered.
    (
        StandIn::__torajs_uncaught_error_render_slow,
        &["___torajs_register_native_error"],
        46,
    ),
    // a struct instance's expando legs (r502, the A5 shape on
    // `Tag::Obj`): a bag to release and — for a fields-all-scalar
    // instance — a bag to buffer a cycle through; only
    // `__torajs_obj_props_attach` gives an instance a bag.
    (
        StandIn::__torajs_obj_props_drop_slow,
        &["___torajs_obj_props_attach"],
        47,
    ),
    (
        StandIn::__torajs_obj_buffer_slow,
        &["___torajs_obj_props_attach"],
        48,
    ),
    // the typed field-write guard (r503): a struct cell's store is
    // anything but one store only under FLAG_FROZEN (written by
    // `__torajs_obj_freeze` alone) or FLAG_OBJ_EXOTIC_FIELD (written
    // by `__torajs_obj_flag_exotic_field` alone); the read guard asks
    // only the second bit.
    (
        StandIn::__torajs_obj_field_set_exotic,
        &["___torajs_obj_freeze", "___torajs_obj_flag_exotic_field"],
        50,
    ),
    (
        StandIn::__torajs_obj_field_get_exotic,
        &["___torajs_obj_flag_exotic_field"],
        57,
    ),
    // the typed sort lane's exotic divert: taken only under
    // FLAG_ARR_EXOTIC_INDEX (`__torajs_arr_flag_exotic` alone) or
    // FLAG_ARR_ANY | FLAG_ARR_ANY_HOLEY (`__torajs_arr_flag_any_holey`
    // alone); the kernel behind it is the whole any-world sort walk.
    (
        StandIn::__torajs_arr_sort_exotic,
        &["___torajs_arr_flag_exotic", "___torajs_arr_flag_any_holey"],
        51,
    ),
    // a typed array's read at a non-integral index, slow leg: taken
    // only for a cell with a props bag (the two bag creators), under
    // a minted builtin prototype (the one mint entry) or wearing
    // FLAG_SUBCLASSED (`__torajs_arr_subclass_alloc` alone).
    (
        StandIn::__torajs_arr_typed_nonint_f64_slow,
        &NAMED_PROP_WRITERS,
        52,
    ),
    (
        StandIn::__torajs_arr_typed_nonint_str_slow,
        &NAMED_PROP_WRITERS,
        53,
    ),
    // the static map lane's hole arm in the loop copy a holey source
    // runs: reached only after the header probe found the exotic,
    // slot-hole or sparse-tail bit, one writer entry each.
    (
        StandIn::__torajs_arr_map_hole_slow,
        &[
            "___torajs_arr_flag_exotic",
            "___torajs_arr_flag_any_holey",
            "___torajs_arr_flag_sparse_tail",
        ],
        54,
    ),
    // the `boolean[]` / pointer-element twin of the typed keyed read
    // (fam 52 / 53), same enablers.
    (
        StandIn::__torajs_arr_typed_nonint_any_slow,
        &NAMED_PROP_WRITERS,
        56,
    ),
    // a RegExp's lastIndex read in boxed form (a non-number stored
    // verbatim): only the any lane's store and the descriptor define
    // put a value there; numeric form never calls the seam.
    (
        StandIn::__torajs_regex_last_index_boxed_num,
        &[
            "___torajs_regex_last_index_store_boxed",
            "___torajs_regex_last_index_define",
        ],
        60,
    ),
    // `shift` on a non-writable length that is not frozen: the flag's
    // one writer outside a freeze is the descriptor define.
    (
        StandIn::__torajs_arr_shift_ro_length_slow,
        &["___torajs_arr_flag_length_ro"],
        61,
    ),
    // the unhandled-rejection reporter's Error-instance rendering, the
    // uncaught one's (fam 46) twin on the same guard: the exit sweep
    // that reaches it is live in every program that can reject.
    (
        StandIn::__torajs_unhandled_error_render_slow,
        &["___torajs_register_native_error"],
        62,
    ),
    // the thenable probe on a handler's or an async body's object
    // return: only a call site with an object or `any` return form
    // (the compiler roots the mark entry for one) or a handler's any
    // twin hands the settle an object.
    (
        StandIn::__torajs_promise_settle_thenable_slow,
        &[
            "___torajs_promise_obj_return_mark",
            "___torajs_then_twin_run",
        ],
        63,
    ),
    // `in` along a re-parented struct's user link: only the flag's one
    // writer makes a struct cell carry one.
    (
        StandIn::__torajs_struct_lacks_in_user_proto_slow,
        &["___torajs_struct_user_proto_raise"],
        64,
    ),
    // `JSON.stringify`'s general walk over a typed instance: the unfold
    // takes it only under the exotic-field bit (one writer) or the
    // expando bit (set only once a props bag exists, and only the
    // attach entry gives an instance one).
    (
        StandIn::__torajs_anyv_json_stringify_exotic_obj,
        &[
            "___torajs_obj_flag_exotic_field",
            "___torajs_obj_props_attach",
        ],
        65,
    ),
    // the target-forward of §10.5.6 [[DefineOwnProperty]] on a Proxy
    // (step 6.a): only that kernel calls the seam, always with a Proxy
    // cell's target, and the create entry is the one writer of the
    // tag (the revocable entry wraps it). Stubbed, the runtime
    // descriptor read leaves every program that reaches the proxy
    // kernel only through the any lane's member set. Id 66 has no
    // subject of its own: a longer subject table grows the reject
    // pad that every program links.
    (
        StandIn::__torajs_dynobj_define_from_desc_forward,
        &PROXY_MAKERS,
        66,
    ),
    // the Proxy internal methods other runtime crates call on a cell
    // whose tag they read as Proxy (§10.5.1 / .2 / .3 from torajs-meta,
    // §10.5.6 from the dynobj define, the value drop's Proxy arm), and
    // nothing in torajs-anyvalue calls by name, so the stub reaches
    // every call. Same enablers and the same pad as the forward above.
    (StandIn::__torajs_proxy_get_prototype_of, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_set_prototype_of, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_is_extensible, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_define_from_flags, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_drop, &PROXY_MAKERS, 66),
    (
        StandIn::__torajs_proxy_get_own_descriptor,
        &PROXY_MAKERS,
        66,
    ),
    // the any lane's own Proxy branches, each behind a seam of
    // torajs-dispatch (`torajs-anyvalue/src/proxy_seam.rs`)
    (StandIn::__torajs_proxy_set_slow, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_has_slow, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_delete_slow, &PROXY_MAKERS, 66),
    (
        StandIn::__torajs_proxy_own_descriptor_slow,
        &PROXY_MAKERS,
        66,
    ),
    (StandIn::__torajs_proxy_create_data_slow, &PROXY_MAKERS, 66),
    (StandIn::__torajs_proxy_receiver_set_slow, &PROXY_MAKERS, 66),
    // a box's release past its Copy test, the one road to the payload
    // releases and the collector's buffer: only the heap and `any`
    // alloc entries and the retype make a box that is not Copy, so a
    // program whose boxes are all Copy links neither.
    (
        StandIn::__torajs_capture_box_release_held,
        &[
            "___torajs_capture_box_alloc",
            "___torajs_capture_box_alloc_any",
            "___torajs_capture_box_retype",
        ],
        66,
    ),
    // a guarded replace walk's two roads past a `compile`: the lookup
    // of the body it began with, taken only once the cell's generation
    // moved, and the release of parked bodies, taken only while one is
    // parked. Only the in-place compile moves a generation or parks a
    // body. Neither caller checks for a pending throw, so both land on
    // the trap pad; id 68 is named only in its line.
    (
        StandIn::__torajs_regex_walk_parked,
        &["___torajs_regex_compile_inplace"],
        68,
    ),
    (
        StandIn::__torajs_regex_walk_release_parked,
        &["___torajs_regex_compile_inplace"],
        68,
    ),
    // the instanceof read over a class object with no own prototype:
    // only the Proxy constructor value's entry makes such a class
    // object. The caller uses the answer as a boolean, so it lands on
    // the trap pad; id 69 is named only in its line.
    (
        StandIn::__torajs_class_has_instance_inherited,
        &["___torajs_proxy_ctor_value"],
        69,
    ),
];

/// The one writer of the Proxy tag and the entry that wraps it.
const PROXY_MAKERS: [&str; 2] = ["___torajs_proxy_create", "___torajs_proxy_revocable"];

/// Every entry that turns an array's NULL props slot into a bag; the
/// index-only attach (holes) is a bag writer but never a named one.
const BAG_WRITERS: [&str; 3] = [
    "___torajs_arr_props_attach",
    "___torajs_arrprops_attach_exec3",
    "___torajs_arr_props_attach_index",
];

const NAMED_PROP_WRITERS: [&str; 4] = [
    "___torajs_arr_props_attach",
    "___torajs_arrprops_attach_exec3",
    "___torajs_get_builtin_prototype",
    "___torajs_arr_subclass_alloc",
];

/// Seams whose stub answers 0 instead of rejecting: the call is made on
/// every road through its kernel, and with the guard dead 0 is the
/// exact answer. (shadowed seam, entries whose text liveness
/// un-assumes the stub)
pub(super) const ZERO_STUBS: [(StandIn, &[&str]); 1] = [
    // the thenable probe on a combinator's result: any combinator entry
    // but `Promise.all`'s proved one, which stands on the `then` closure
    // proof, can settle a value that has a `then`. Every one of the
    // others runs §27.2.4.7 PromiseResolve over its elements through
    // the any lane's kernel (the sync entries on an any-shape input, the
    // dyn ones on every element), which the proved entry never calls, so
    // that one name stands for all eleven, and every `tr build` pays the
    // judgment for one guard name instead of eleven.
    (
        StandIn::__torajs_combinator_result_thenable_slow,
        &["___torajs_anyv_promise_resolve"],
    ),
];

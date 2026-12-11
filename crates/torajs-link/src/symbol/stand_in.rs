//! The runtime definitions a program or the linker can supply.

macro_rules! stand_ins {
    ($($name:ident,)*) => {
        /// A runtime C definition the program or linker can supply.
        #[allow(non_camel_case_types)]
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        pub enum StandIn {
            $($name,)*
        }

        impl StandIn {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            pub const fn c_name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name),)* }
            }

            pub const fn macho_name(self) -> &'static str {
                match self { $(Self::$name => concat!("_", stringify!($name)),)* }
            }

        }
    }
}

stand_ins! {
    // the allocator pair the build synthesizes
    __torajs_obj_drop_sized,
    __torajs_obj_alloc,
    // the program-side tables the runtime reads by C name
    __torajs_class_layouts,
    __torajs_n_class_layouts,
    __torajs_fn_name_table,
    __torajs_fn_name_table_count,
    __torajs_class_name_table,
    __torajs_n_class_names,
    __torajs_then_twins,
    // dispatch arms
    __torajs_dispatch_str_arm,
    __torajs_dispatch_arr_arm,
    __torajs_dispatch_dynobj_arm,
    __torajs_dispatch_struct_arm,
    __torajs_dispatch_mapset_arm,
    __torajs_dispatch_iter_arm,
    __torajs_dispatch_buffer_arm,
    __torajs_dispatch_date_arm,
    __torajs_dispatch_promise_arm,
    __torajs_dispatch_regexp_arm,
    __torajs_dispatch_bigint_arm,
    __torajs_dispatch_symbol_arm,
    __torajs_dispatch_closure_arm,
    __torajs_dispatch_weak_arm,
    __torajs_dispatch_num_arm,
    // family printers
    __torajs_regex_print_inline,
    __torajs_map_print,
    __torajs_set_print,
    __torajs_map_print_at,
    __torajs_set_print_at,
    __torajs_promise_print,
    __torajs_date_to_iso_string,
    __torajs_arraybuffer_print,
    __torajs_typedarray_print,
    __torajs_dataview_print,
    __torajs_bigint_print_inline,
    __torajs_symbol_print_inline,
    __torajs_fn_print_inline,
    __torajs_anyv_struct_print_inline,
    __torajs_anyv_struct_print_inline_at,
    __torajs_struct_put_own_rows_at,
    __torajs_arr_print_any,
    __torajs_arr_print_any_at,
    __torajs_obj_print_any,
    __torajs_obj_print_any_at,
    // ns static, ctor date, absent settle
    __torajs_ns_static_cell,
    __torajs_ctor_date_call,
    __torajs_obj_absent_settle,
    // regexp world seams
    __torajs_regexp_protocol_call,
    __torajs_regexp_protocol_run,
    __torajs_ctor_regexp_build,
    // symbol stubs
    __torajs_arr_join_exotic,
    __torajs_arr_species_guard_slow,
    __torajs_arr_drop_props_slow,
    __torajs_arr_drop_subclass_slow,
    __torajs_closure_drop_props_slow,
    __torajs_uncaught_error_render_slow,
    __torajs_obj_props_drop_slow,
    __torajs_obj_buffer_slow,
    __torajs_obj_field_set_exotic,
    __torajs_obj_field_get_exotic,
    __torajs_arr_sort_exotic,
    __torajs_arr_typed_nonint_f64_slow,
    __torajs_arr_typed_nonint_str_slow,
    __torajs_arr_map_hole_slow,
    __torajs_arr_typed_nonint_any_slow,
    __torajs_regex_last_index_boxed_num,
    __torajs_arr_shift_ro_length_slow,
    __torajs_unhandled_error_render_slow,
    __torajs_promise_settle_thenable_slow,
    __torajs_struct_lacks_in_user_proto_slow,
    __torajs_anyv_json_stringify_exotic_obj,
    __torajs_dynobj_define_from_desc_forward,
    __torajs_proxy_get_prototype_of,
    __torajs_proxy_set_prototype_of,
    __torajs_proxy_is_extensible,
    __torajs_proxy_define_from_flags,
    __torajs_proxy_drop,
    __torajs_proxy_get_own_descriptor,
    __torajs_proxy_set_slow,
    __torajs_proxy_has_slow,
    __torajs_proxy_delete_slow,
    __torajs_proxy_own_descriptor_slow,
    __torajs_proxy_create_data_slow,
    __torajs_proxy_receiver_set_slow,
    __torajs_capture_box_release_held,
    __torajs_regex_walk_parked,
    __torajs_regex_walk_release_parked,
    __torajs_class_has_instance_inherited,
    // zero stubs
    __torajs_combinator_result_thenable_slow,
    // function-kind seams
    __torajs_genfn_proto,
    __torajs_genfn_ctor,
    __torajs_asyncfn_proto,
    __torajs_asyncfn_ctor,
    // url inspect installs, weak hook
    __torajs_url_inspect_install,
    __torajs_url_params_inspect_install,
    __torajs_blob_inspect_install,
    __torajs_weakref_target_dying,
    // buffer kernels
    __torajs_arraybuffer_byte_length,
    __torajs_arraybuffer_create,
    __torajs_arraybuffer_detached,
    __torajs_arraybuffer_drop,
    __torajs_arraybuffer_immutable,
    __torajs_arraybuffer_max_byte_length,
    __torajs_arraybuffer_resizable,
    __torajs_arraybuffer_resize,
    __torajs_arraybuffer_slice,
    __torajs_arraybuffer_slice_to_immutable,
    __torajs_arraybuffer_transfer,
    __torajs_dataview_buffer,
    __torajs_dataview_byte_length,
    __torajs_dataview_byte_offset,
    __torajs_dataview_create,
    __torajs_dataview_drop,
    __torajs_dataview_get,
    __torajs_dataview_set,
    __torajs_typedarray_at,
    __torajs_typedarray_buffer,
    __torajs_typedarray_byte_length,
    __torajs_typedarray_byte_offset,
    __torajs_typedarray_bytes_per_element,
    __torajs_typedarray_copy_within,
    __torajs_typedarray_create,
    __torajs_typedarray_create_same_type,
    __torajs_typedarray_drop,
    __torajs_typedarray_fill,
    __torajs_typedarray_includes,
    __torajs_typedarray_index_get,
    __torajs_typedarray_index_of,
    __torajs_typedarray_index_set,
    __torajs_typedarray_is_immutable,
    __torajs_typedarray_kind,
    __torajs_typedarray_last_index_of,
    __torajs_typedarray_length,
    __torajs_typedarray_reverse,
    __torajs_typedarray_set,
    __torajs_typedarray_slice,
    __torajs_typedarray_subarray,
    __torajs_typedarray_to_reversed,
    __torajs_typedarray_validate,
    __torajs_typedarray_validate_write,
    __torajs_typedarray_with,
    __torajs_uint8array_set_from_base64,
    __torajs_uint8array_set_from_hex,
    __torajs_uint8array_to_base64,
    __torajs_uint8array_to_hex,
    // denied kernels
    __torajs_fetch_sync,
    __torajs_fetch_abortable,
    __torajs_fetch_response,
    __torajs_fetch_abort,
    __torajs_fetch_body,
    __torajs_net_listen,
    __torajs_net_connect,
    __torajs_net_stream_listen,
    __torajs_net_stream_connect,
}

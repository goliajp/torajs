//! §20.1.2.{9,2,4,3} getOwnPropertyDescriptors / create /
//! defineProperty / defineProperties as calls through a value. Each
//! arm calls the same kernels, in the same order, that the direct
//! call lowering emits for any-typed arguments. A receiver's header
//! cell keeps its address while properties are defined (a resize
//! swaps only the storage), so the kernels get a local slot.

use core::ffi::c_void;

use crate::index_any_keyed::{__torajs_anyv_property_key_drop, __torajs_anyv_to_property_key};
use crate::nanbox::{VALUE_UNDEFINED, box_void_ptr};
use crate::nanbox_encode::__torajs_anyv_cell_ptr;

use super::ns_static::{arg_at, own};
use super::ns_static_table::{
    __torajs_anyv_define_props_source_gate, __torajs_anyv_get_property_descriptors,
    __torajs_anyv_throw_typeerror_if_not_desc_object, __torajs_anyv_throw_typeerror_if_not_object,
    __torajs_anyv_throw_typeerror_if_props_null_only,
    __torajs_anyv_throw_typeerror_if_props_nullish, __torajs_dynobj_alloc,
    __torajs_dynobj_define_from_desc, __torajs_dynobj_define_properties_from,
    __torajs_object_create_check_proto, __torajs_object_create_link_proto, __torajs_throw_check,
};

#[derive(Clone, Copy)]
pub(super) enum DefineStatic {
    Descriptors,
    Create,
    Property,
    Properties,
}

fn thrown() -> bool {
    unsafe { __torajs_throw_check() != 0 }
}

pub(super) unsafe fn define_static(which: DefineStatic, argv: *const u64, argc: i64) -> u64 {
    unsafe {
        let a = |i| arg_at(argv, argc, i);
        match which {
            // the kernel answers an owned bag, or the throw placeholder
            DefineStatic::Descriptors => __torajs_anyv_get_property_descriptors(a(0)),
            DefineStatic::Create => create(a(0), argc, a(1)),
            DefineStatic::Property => define_property(a(0), a(1), a(2)),
            DefineStatic::Properties => define_properties(a(0), a(1)),
        }
    }
}

unsafe fn create(proto: u64, argc: i64, props: u64) -> u64 {
    unsafe {
        __torajs_object_create_check_proto(proto);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        let obj = __torajs_dynobj_alloc();
        __torajs_object_create_link_proto(obj, proto);
        let boxed = box_void_ptr(obj);
        if argc >= 2 && props != VALUE_UNDEFINED {
            __torajs_anyv_throw_typeerror_if_props_null_only(props);
            if !thrown() {
                let src = __torajs_anyv_define_props_source_gate(props);
                if !thrown() {
                    let mut slot = obj;
                    __torajs_dynobj_define_properties_from(&mut slot, src);
                }
            }
            if thrown() {
                crate::nanbox_ffi::__torajs_anyv_rc_dec(boxed);
                return VALUE_UNDEFINED;
            }
        }
        boxed
    }
}

unsafe fn define_property(o: u64, key_any: u64, desc: u64) -> u64 {
    unsafe {
        __torajs_anyv_throw_typeerror_if_not_object(o);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        // §20.1.2.4: ToPropertyKey (step 2) runs before the descriptor
        // is read (step 3), so a key hook fires even for a bad desc
        let key = __torajs_anyv_to_property_key(key_any);
        if key.is_null() || thrown() {
            __torajs_anyv_property_key_drop(key);
            return VALUE_UNDEFINED;
        }
        __torajs_anyv_throw_typeerror_if_not_desc_object(desc);
        if thrown() {
            __torajs_anyv_property_key_drop(key);
            return VALUE_UNDEFINED;
        }
        let mut target = __torajs_anyv_cell_ptr(o) as *mut c_void;
        __torajs_dynobj_define_from_desc(
            &mut target,
            key,
            __torajs_anyv_cell_ptr(desc) as *const c_void,
        );
        __torajs_anyv_property_key_drop(key);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        own(o)
    }
}

unsafe fn define_properties(o: u64, props: u64) -> u64 {
    unsafe {
        __torajs_anyv_throw_typeerror_if_not_object(o);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        __torajs_anyv_throw_typeerror_if_props_nullish(props);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        let src = __torajs_anyv_define_props_source_gate(props);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        let mut target = __torajs_anyv_cell_ptr(o) as *mut c_void;
        __torajs_dynobj_define_properties_from(&mut target, src);
        if thrown() {
            return VALUE_UNDEFINED;
        }
        own(o)
    }
}

//! The class-touched test the struct lane's table answers sit behind:
//! a class's dispatch and accessor tables only know what the class
//! declared, so once a user write reaches a prototype on its chain the
//! prototype object answers instead.

use core::ffi::c_void;

use torajs_abi::dynobj::{CLASS_TOUCHED_ANY, CLASS_TOUCHED_PROTO};

unsafe extern "C" {
    /// torajs-meta — a struct cell's class prototype (`__proto_<C>`);
    /// 0 when the class tag was never registered.
    fn __torajs_obj_proto_borrowed(cell: *const c_void) -> u64;
}

/// Whether a user write reached a prototype on the chain of the class of
/// `class_tag`: what [[Get]] answers for a name may then differ from the
/// tables, which only know what the class declared.
pub(crate) fn proto_touched(class_tag: u32) -> bool {
    torajs_rc::class_touched::class_touched(class_tag) & CLASS_TOUCHED_PROTO != 0
}

/// Whether the class tables must not answer for the struct cell `cell`
/// of class `class_tag`: a write reached its class's prototype chain
/// and the cell has a prototype object for the walk to read instead.
/// A tag past the registry reads the slot every write raises, and one
/// that is no generic specialization has no registered prototype: its
/// tables stay the only answer (and miss a write to its own
/// prototype).
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell.
pub(crate) unsafe fn tables_stale(cell: *const c_void, class_tag: u32) -> bool {
    proto_touched(class_tag)
        && ((class_tag as usize) < CLASS_TOUCHED_ANY
            || unsafe { __torajs_obj_proto_borrowed(cell) } != 0)
}

/// Whether the class accessor half the table resolved for `prop` must
/// not answer ([`tables_stale`]): the prototype's reified accessor pair
/// (or its absence) answers by [[Get]] / [[Set]] instead. A private
/// accessor (`__priv_` names) is on no prototype and always answers
/// from the table. Asked only after the table holds the half, so a read
/// that finds no class accessor never pays the load.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell.
pub(crate) unsafe fn hides_class_accessor(
    cell: *const c_void,
    class_tag: u32,
    prop: &[u8],
) -> bool {
    !prop.starts_with(b"__priv_") && unsafe { tables_stale(cell, class_tag) }
}

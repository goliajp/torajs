//! Whether the struct cell of an object of no class passes a class slot
//! whose readers read every field by name (`OPEN`) as it is.
//!
//! A by-name read of a heap field answers the cell the object's own
//! slot holds, an object only when it fits the field's class, trusting
//! the rest (an array's block and elements, a closure's signature) to
//! be of the field's type (`named_cell.rs` in `struct_field_ffi`). A
//! checked crossing earns that trust; an object let in through `any`
//! earns it here, field by field, or is copied instead. What is judged
//! is the field's own data, read without running anything. An accessor
//! needs nothing: a by-name read runs it and casts its answer, trusting
//! no slot. A field deleted or missing from the object's layout is left
//! to the copy, which reads it with [[Get]]. A field whose read judges
//! the value it answers needs nothing; an array field passes when its
//! cell is a typed block of the field's element kind (any array for an
//! `any[]` field) whose heap elements pass in turn; a cell field when
//! it wears the field's heap tag; an object field when the object's
//! slot would take it as it is, an object of no class under an `OPEN`
//! node by the same judgment. An object met again on the way is taken
//! to pass, so a cycle ends.

use torajs_rc::{
    ARR_KIND_HEAP, ARR_KIND_UNSET, FLAG_ARR_ANY, FLAG_ARR_EXOTIC_INDEX, FLAG_ARR_SPARSE_TAIL,
    HeapHeader, Tag,
};

use super::{CLASS, HELD, OPEN, class_instance, listed};
use crate::anyv_cast::cell_tag;
use crate::anyv_cast::plan::{
    ANY, ARR, BOOL, BOXED, CELL, INT, MEMBER, NUM, OBJ, OPT, Plan, REF, STR, Walk,
};
use crate::arg_struct_coerce::__torajs_anyv_struct_fits;
use crate::nanbox::{AnyValue, as_void_ptr, is_cell, is_null, is_undefined};
use crate::struct_probe::field_read::own_slot::struct_field_is_accessor;

const ARR_LEN_OFF: usize = 8;

unsafe extern "C" {
    /// `struct_probe` — the field's own data as a borrowed box; 0 when
    /// the layout has no such field, it was deleted, or it is an
    /// accessor now.
    fn __torajs_struct_field_read_anyv(
        obj: *mut core::ffi::c_void,
        name: *const u8,
        name_len: u32,
        out_anyv: *mut u64,
    ) -> i64;
    fn __torajs_arr_get_any_boxed(arr: *const core::ffi::c_void, i: u64) -> u64;
}

/// The objects under judgment, by the node judging them: a few, so a
/// list searched in turn.
type Seen = Vec<(AnyValue, usize)>;

impl<W: Walk> Plan<W> {
    /// Whether every field of the OBJ node `at` holds, under its name
    /// in the struct cell `v`, a value the slot's readers take as it is.
    ///
    /// # Safety
    /// `at` is an OBJ node; `v` is a live `Tag::Obj` cell.
    pub(super) unsafe fn fields_as_is(&self, at: usize, v: AnyValue) -> bool {
        unsafe { self.fields_seen(at, v, &mut Seen::new()) }
    }

    /// [`Self::fields_as_is`], `seen` holding the objects already
    /// under judgment.
    ///
    /// # Safety
    /// As [`Self::fields_as_is`].
    unsafe fn fields_seen(&self, at: usize, v: AnyValue, seen: &mut Seen) -> bool {
        if seen.contains(&(v, at)) {
            return true;
        }
        seen.push((v, at));
        let mut field = at + 16;
        for _ in 0..self.u16(at + 14) {
            let len = self.u16(field + 8) as usize;
            let mut node = field + 10 + len;
            if self.u8(node) == MEMBER {
                node += 1;
            }
            if !self.judged_by_value(node) {
                let name = unsafe { self.base.add(field + 10) };
                let name_bytes = unsafe { core::slice::from_raw_parts(name, len) };
                let mut g = 0u64;
                let own = unsafe {
                    __torajs_struct_field_read_anyv(as_void_ptr(v), name, len as u32, &mut g)
                };
                let fits = match own {
                    0 => unsafe { struct_field_is_accessor(as_void_ptr(v), name_bytes) },
                    _ => unsafe { self.as_is(node, g, seen) },
                };
                if !fits {
                    return false;
                }
            }
            field = self.u32(field) as usize;
        }
        true
    }

    /// Whether a by-name read of a field of node `node` judges the
    /// value it answers by the value alone.
    fn judged_by_value(&self, node: usize) -> bool {
        match self.u8(node) {
            ANY | INT | NUM | BOOL | STR | BOXED => true,
            OPT => self.judged_by_value(node + 1),
            _ => false,
        }
    }

    /// Whether the node `node` takes the value `g` as it is.
    ///
    /// # Safety
    /// `node` is a node of this plan; a cell payload of `g` is live.
    unsafe fn as_is(&self, node: usize, g: AnyValue, seen: &mut Seen) -> bool {
        match self.u8(node) {
            OPT if is_undefined(g) || is_null(g) => true,
            OPT => unsafe { self.as_is(node + 1, g, seen) },
            REF => unsafe { self.as_is(self.u32(node + 1) as usize, g, seen) },
            _ if !is_cell(g) => false,
            STR => (unsafe { cell_tag(g) }) == Tag::Str as u16,
            CELL => (unsafe { cell_tag(g) }) == self.u16(node + 1),
            ARR => {
                (unsafe { cell_tag(g) }) == Tag::Arr as u16
                    && unsafe { self.block_as_is(node, g, seen) }
            }
            OBJ => {
                (unsafe { cell_tag(g) }) == Tag::Obj as u16
                    && unsafe { self.obj_as_is(node, g, seen) }
            }
            _ => false,
        }
    }

    /// Whether the array `g` is a block the ARR node `node` reads as
    /// it is: raw slots of the node's element kind, each heap element
    /// one the element node takes as it is.
    ///
    /// # Safety
    /// `node` is an ARR node; `g` is a live Arr cell.
    unsafe fn block_as_is(&self, node: usize, g: AnyValue, seen: &mut Seen) -> bool {
        let elem = node + 2;
        let hdr = unsafe { &*as_void_ptr(g).cast::<HeapHeader>() };
        let have = hdr.arr_elem_kind();
        match self.u8(elem) {
            ANY => true,
            INT | NUM | BOOL => {
                hdr.flags & FLAG_ARR_ANY == 0
                    && (have == u16::from(self.u8(node + 1)) || have == ARR_KIND_UNSET)
            }
            _ => {
                const UNFIT: u16 = FLAG_ARR_ANY | FLAG_ARR_EXOTIC_INDEX | FLAG_ARR_SPARSE_TAIL;
                let p = as_void_ptr(g);
                let len = unsafe { p.cast::<u8>().add(ARR_LEN_OFF).cast::<u64>().read() };
                hdr.flags & UNFIT == 0
                    && (have == ARR_KIND_HEAP || (have == ARR_KIND_UNSET && len == 0))
                    && (0..len).all(|i| {
                        let e = unsafe { __torajs_arr_get_any_boxed(p, i) };
                        unsafe { self.as_is(elem, e, seen) }
                    })
            }
        }
    }

    /// Whether the OBJ node `node` takes the `Tag::Obj` cell `g` as it
    /// is: a cell of its layout, an instance of a class its list holds
    /// from outside the hierarchy, or under an `OPEN` node an object of
    /// no class whose fields pass.
    ///
    /// # Safety
    /// `node` is an OBJ node; `g` is a live `Tag::Obj` cell.
    unsafe fn obj_as_is(&self, node: usize, g: AnyValue, seen: &mut Seen) -> bool {
        let flags = self.u8(node + 1);
        let kin = match self.u32(node + 6) {
            super::NO_LIST => core::ptr::null(),
            idx => self.class_list(idx),
        };
        let p = as_void_ptr(g);
        (unsafe { __torajs_anyv_struct_fits(g, self.u32(node + 2), kin) } == 1)
            || (flags & HELD != 0 && !kin.is_null() && unsafe { listed(p, kin) })
            || (flags & OPEN != 0
                && !(flags & CLASS != 0 && unsafe { class_instance(p) })
                && unsafe { self.fields_seen(node, g, seen) })
    }
}

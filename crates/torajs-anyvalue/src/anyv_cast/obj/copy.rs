//! The copy an object node makes of an object of no class, field by
//! field. Moved out of [`super`].

use core::ffi::c_void;

use torajs_rc::Tag;

use super::{OBJ_VTABLE_OFF, calloc};
use crate::anyv_cast::plan::{Fail, Field, MEMBER, Plan, Walk};
use crate::arg_struct_coerce::{OBJ_CLASS_TAG_OFF, OBJ_HEADER_SIZE, OBJ_TAG_OFF};
use crate::nanbox::AnyValue;

impl<W: Walk> Plan<W> {
    /// A fresh cell of the OBJ node `at`'s layout (tag `class_tag`),
    /// each field read from `v` by name and cast by its node.
    ///
    /// # Safety
    /// `at` is an OBJ node; `v` is a live object cell.
    pub(super) unsafe fn copy(&self, at: usize, v: AnyValue, class_tag: u32) -> Result<u64, Fail> {
        let n = self.u16(at + 14) as usize;
        // the copy exists before its fields are read, so a field that
        // reaches `v` again answers it
        let cell = unsafe { calloc(OBJ_HEADER_SIZE + n * 8) };
        unsafe {
            *(cell as *mut u32) = 1;
            *(cell.add(OBJ_TAG_OFF) as *mut u16) = Tag::Obj as u16;
            *(cell.add(OBJ_CLASS_TAG_OFF) as *mut u32) = class_tag;
            let vt = if self.vtables.is_null() {
                core::ptr::null_mut()
            } else {
                *self.vtables.add(self.u32(at + 10) as usize)
            };
            *(cell.add(OBJ_VTABLE_OFF) as *mut *mut c_void) = vt;
        }
        self.copies.note_copy(v, at, cell as u64);
        let mut field = at + 16;
        for _ in 0..n {
            let end = self.u32(field) as usize;
            let off = self.u32(field + 4) as usize;
            let len = self.u16(field + 8) as usize;
            let node = field + 10 + len;
            let got = unsafe { self.get(v, field + 10, len) };
            let cast = got.and_then(|g| match self.member {
                Some(member) if self.u8(node) == MEMBER => {
                    let at = Field {
                        cell,
                        off,
                        name: field + 10,
                        len,
                        node: node + 1,
                    };
                    unsafe { member(self, v, g, &at) }
                }
                _ => unsafe { self.field_value(node, g) },
            });
            match cast {
                Ok(bits) => unsafe { (cell.add(off) as *mut u64).write(bits) },
                Err(fail) => {
                    // a field not yet filled is zero, which the drop
                    // of the layout skips
                    unsafe { self.release(at, cell as u64) };
                    return Err(fail);
                }
            }
            field = end;
        }
        Ok(cell as u64)
    }
}

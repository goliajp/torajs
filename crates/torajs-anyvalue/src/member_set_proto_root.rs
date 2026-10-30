//! The two facts every §10.1.9.2 OrdinarySet walk needs at each link
//! — what a cell's [[Prototype]] is, and where its own entries live
//! — for whichever cell shape the link happens to be.
//!
//! The set side used to know only half of the first one. Its walk
//! seeded at the receiver's EXPLICIT [[Prototype]] slot and advanced
//! the same way, so a receiver that never had one — which is every
//! ordinary object, array and function — had no chain at all:
//! `Object.defineProperty(Object.prototype, "zz", {set(){…}});
//! ({}).zz = 1` wrote a fresh own key and never ran the setter, and
//! `Object.prototype.zz` answered the accessor the whole time. The
//! read side closed the same hole twice already (`member_get_own::
//! implicit_proto_parent` for dynobjs, `member_get_symbol::
//! chain_next` for the symbol lane); this is that fact, once, for
//! the write.
//!
//! An implicit link is not a shortcut for "the root". A builtin
//! prototype answers the parent its own clause gives it —
//! `proto_parent_tag` is the one home for which — and everything
//! else answers its family prototype (`recv_proto_family`), which is
//! itself one link below the root for all but %Object.prototype%.

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::member_get_layout::CLOSURE_PROPS_OFF;

/// `DYNOBJ_HDR_FLAG_NULL_PROTO` mirror (torajs-dynobj layout, header
/// flag bit 6) — an `Object.create(null)` shape has no parent at all.
const DYNOBJ_HDR_FLAG_NULL_PROTO: u16 = 1 << 6;

unsafe extern "C" {
    /// torajs-meta — a struct cell's class prototype (`__proto_<C>`),
    /// where a class's runtime-computed accessors reify; 0 when the
    /// class tag was never registered.
    fn __torajs_obj_proto_borrowed(cell: *const c_void) -> u64;
}

/// A cell's [[Prototype]], explicit link or implicit clause, as the
/// next cell to probe — `None` exactly when the chain ends (an
/// explicit null proto, %Object.prototype% itself, or a family whose
/// prototype singleton was never minted).
///
/// # Safety
/// `cell` is a live heap cell.
pub(crate) unsafe fn chain_parent(cell: u64) -> Option<u64> {
    let ptr = cell as *mut c_void;
    let ctag = unsafe { ptr.cast::<u8>().add(4).cast::<u16>().read() };
    if ctag == Tag::DynObj as u16 {
        let flags = unsafe { ptr.cast::<u8>().add(6).cast::<u16>().read() };
        if flags & DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
            return None;
        }
        if let Some(explicit) = unsafe { crate::member_get_own::user_proto_cell(ptr) } {
            return Some(explicit);
        }
    } else if ctag == Tag::Closure as u16 {
        // Three states, and the middle one is not "no parent": a
        // function that was never re-parented rides the implicit
        // %Function.prototype% clause below.
        match unsafe { crate::member_get_own::closure_user_proto(ptr) } {
            Some(None) => return None,
            Some(Some(explicit)) => return Some(explicit),
            None => {}
        }
    } else if ctag == Tag::Obj as u16 {
        // A struct carries no [[Prototype]] slot; its chain root is
        // the class prototype the class registered.
        let root = unsafe { __torajs_obj_proto_borrowed(ptr.cast()) };
        if crate::nanbox::is_cell(root) {
            return Some(root);
        }
        // A re-parented instance's explicit null ends the chain.
        if unsafe { crate::member_get_layout::obj_user_proto_raised(ptr) } {
            return None;
        }
    }
    unsafe { implicit_parent(ptr) }
}

/// The implicit half — what a cell with no explicit link inherits
/// from. A builtin prototype singleton is one link INTO the chain
/// already, so it answers its clause's parent; anything else answers
/// its own family prototype.
///
/// # Safety
/// `ptr` is a live heap cell.
unsafe fn implicit_parent(ptr: *mut c_void) -> Option<u64> {
    let bp_tag = unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_tag_of(ptr) };
    let tag = if bp_tag >= 0 {
        // The one home for which parent each builtin prototype's own
        // clause gives it; `-1` is %Object.prototype%, where the
        // chain genuinely ends.
        torajs_rc::builtin_proto::proto_parent_tag(bp_tag)
    } else {
        // A shape the family map does not name still inherits from
        // the ordinary root — the typed arrays are the standing case,
        // because the %TypedArray%.prototype link between them and it
        // is a recorded gap. Standing in the root is what every read
        // lane already does for them (`member_get_symbol::dict::chain_next`,
        // `member_get_proto_root`), so the two sides keep answering
        // the same chain instead of inventing a third.
        let family =
            crate::method_value::family::recv_proto_family(crate::nanbox::box_void_ptr(ptr));
        if family < 0 {
            torajs_rc::builtin_proto::OBJECT_PROTO_TAG as i64
        } else {
            family
        }
    };
    if tag < 0 {
        return None;
    }
    let parent = unsafe { torajs_rc::builtin_proto::__torajs_get_builtin_prototype(tag) };
    if parent.is_null() || core::ptr::eq(parent.cast_const(), ptr.cast_const()) {
        return None;
    }
    Some(parent as u64)
}

/// The dynobj table a chain link keeps its own non-index entries in.
///
/// `None` is the shapes whose property face this walk does not model
/// (a recorded boundary — the walk stops rather than guessing);
/// `Some(NULL)` is a modeled shape that simply has no table yet, and
/// the walk keeps climbing past it. Collapsing those two stopped the
/// walk at the first function that had never been assigned to.
///
/// # Safety
/// `cell` is a live heap cell.
pub(crate) unsafe fn entry_dict(cell: u64) -> Option<*const c_void> {
    let ptr = cell as *mut c_void;
    let ctag = unsafe { ptr.cast::<u8>().add(4).cast::<u16>().read() };
    if ctag == Tag::DynObj as u16 {
        return Some(ptr.cast_const());
    }
    // §20.2.3 makes %Function.prototype% a built-in FUNCTION object
    // and §23.1.3 makes Array.prototype an Array exotic, so neither
    // keeps its entries in itself — both use the same `+24` props
    // slot every ordinary function and array does.
    if ctag == Tag::Closure as u16 || ctag == Tag::Arr as u16 {
        return Some(unsafe { *(ptr.cast::<u8>().add(CLOSURE_PROPS_OFF) as *const *const c_void) });
    }
    None
}

/// Whether `cell` is a builtin prototype carrying `key` as one of its
/// virtual accessors (§22.2.6 RegExp's `flags` / flag booleans /
/// `source`, Map / Set `size`, the buffer views' getters). Every one
/// is `{ get, set: undefined }`, so §10.1.9.2 step 3.d refuses the
/// write.
///
/// # Safety
/// `cell` is a live object cell; `key` is a live key cell.
pub(crate) unsafe fn virtual_getter_only(cell: u64, key: *mut c_void) -> bool {
    unsafe {
        let ptag = torajs_rc::builtin_proto::__torajs_builtin_proto_tag_of(cell as *const c_void);
        ptag >= 0
            && (key.cast::<u8>().add(4) as *const u16).read() == torajs_rc::Tag::Str as u16
            && crate::method_support_proto_accessor::live_accessor_mid(ptag, key).is_some()
    }
}

/// Whether `cell` is a struct whose live accessor `key` has a getter
/// and no setter, so §10.1.9.2 step 3.d refuses the write.
///
/// # Safety
/// `cell` is a live object cell; `key` is a live key cell.
pub(crate) unsafe fn struct_getter_only(cell: u64, key: *mut c_void) -> bool {
    use crate::struct_probe::{KIND_GETTER, KIND_SETTER, resolve};
    let ptr = cell as *mut c_void;
    unsafe {
        if ptr.cast::<u8>().add(4).cast::<u16>().read() != Tag::Obj as u16
            || crate::member_get_layout::obj_user_proto_raised(ptr)
        {
            return false;
        }
        let k = torajs_rc::str_wtf8::StrWtf8::of(key);
        let prop = core::slice::from_raw_parts(k.as_ptr(), k.len() as usize);
        resolve(ptr, prop, KIND_SETTER).is_none() && resolve(ptr, prop, KIND_GETTER).is_some()
    }
}

/// A getter-only link's refusal: the payload is spent, and strict code
/// (§6.2.5.6) records the TypeError. Answers the refused verdict, 0.
///
/// # Safety
/// `(tag, value)` is a payload the caller owns.
pub(crate) unsafe fn refuse_getter_only(tag: u64, value: u64, throw_on_refusal: bool) -> i64 {
    unsafe {
        crate::member_set::drop_payload(tag, value);
        if throw_on_refusal {
            crate::member_set::__torajs_throw_type_error(
                c"Attempted to assign to readonly property.".as_ptr(),
            );
        }
    }
    0
}

//! Classes whose instances print a body of their own instead of their
//! rows, the way a host object with a custom inspect does (bun's `URL`).
//! The archive that implements such a class adds a hook per class tag
//! at program start; the struct printer writes the name prefix, then
//! the hook writes the `{ … }` block. A hook answers for its own tag
//! only: a class's name is no identity (a class expression carries the
//! name it was written with), so the archive adds one hook for each tag
//! the class's instances wear, a generic subclass's specializations
//! included.
//!
//! A program that adds no hook pays one load and one branch for each
//! instance it prints ([`any`]).

use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicPtr, Ordering};

/// Writes the block of the instance `cell` to the printer's output.
pub type Body = unsafe extern "C" fn(cell: *const c_void);

struct Hook {
    next: *mut Hook,
    class_tag: u32,
    body: Body,
}

/// The hooks added so far, newest first; nodes are never freed.
static HOOKS: AtomicPtr<Hook> = AtomicPtr::new(null_mut());

/// Whether any hook was ever added.
#[inline(always)]
pub(crate) fn any() -> bool {
    !HOOKS.load(Ordering::Relaxed).is_null()
}

/// Instances wearing `class_tag` print their block through `body`.
#[unsafe(no_mangle)]
pub extern "C" fn __torajs_struct_inspect_hook_add(class_tag: u32, body: Body) {
    let mut next = HOOKS.load(Ordering::Relaxed);
    let hook = Box::into_raw(Box::new(Hook {
        next,
        class_tag,
        body,
    }));
    while let Err(head) =
        HOOKS.compare_exchange_weak(next, hook, Ordering::Release, Ordering::Relaxed)
    {
        next = head;
        // SAFETY: the node is not published yet, so nothing else reads it
        unsafe { (*hook).next = next };
    }
}

/// Print the block of `cell` through the hook of `class_tag`; 0 when
/// the class has none and nothing was written.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell wearing `class_tag`.
#[unsafe(no_mangle)]
#[inline(never)]
pub unsafe extern "C" fn __torajs_struct_inspect_hook_run(
    cell: *const c_void,
    class_tag: u32,
) -> i32 {
    match find(class_tag) {
        Some(body) => {
            unsafe { body(cell) };
            1
        }
        None => 0,
    }
}

/// The hook added for `class_tag`.
fn find(class_tag: u32) -> Option<Body> {
    let mut hook = HOOKS.load(Ordering::Acquire);
    // SAFETY: a node is written once, before it is published, and
    // lives for the rest of the process
    while let Some(h) = unsafe { hook.as_ref() } {
        if h.class_tag == class_tag {
            return Some(h.body);
        }
        hook = h.next;
    }
    None
}

/// Whether the class of the `Tag::Obj` cell `cell` has a hook: such an
/// instance prints its block past the printer's depth limit too.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_struct_inspect_hooked(cell: *const c_void) -> i32 {
    if !any() {
        return 0;
    }
    let class_tag = unsafe {
        cell.cast::<u8>()
            .add(torajs_abi::obj::CLASS_TAG_OFF)
            .cast::<u32>()
            .read()
    };
    i32::from(find(class_tag).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicU32;

    static SEEN: AtomicU32 = AtomicU32::new(0);

    unsafe extern "C" fn seen(_cell: *const c_void) {
        SEEN.fetch_add(1, Ordering::Relaxed);
    }

    #[test]
    fn a_hook_answers_for_its_class_tag_only() {
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 7) },
            0
        );
        __torajs_struct_inspect_hook_add(7, seen);
        __torajs_struct_inspect_hook_add(9, seen);
        assert!(any());
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 7) },
            1
        );
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 8) },
            0
        );
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 9) },
            1
        );
        assert_eq!(SEEN.load(Ordering::Relaxed), 2);
    }

    unsafe extern "C" fn quiet(_cell: *const c_void) {}

    #[test]
    fn hooks_added_at_once_from_many_threads_are_all_kept() {
        let threads: Vec<_> = (0..8u32)
            .map(|t| {
                std::thread::spawn(move || {
                    for i in 0..200 {
                        __torajs_struct_inspect_hook_add(1_000 + t * 200 + i, quiet);
                    }
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
        for tag in 1_000..1_000 + 8 * 200 {
            assert!(find(tag).is_some(), "tag {tag}");
        }
    }
}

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

/// Writes the block of the instance `cell` to the printer's output,
/// the instance itself printed at the column `indent`.
pub type Body = unsafe extern "C" fn(cell: *const c_void, indent: u32);

struct Hook {
    next: *mut Hook,
    class_tag: u32,
    body: Body,
    /// What the instance prints as past the printer's depth limit; empty
    /// when it prints its block at any depth.
    cut: &'static [u8],
}

/// The hooks added so far, newest first; nodes are never freed.
static HOOKS: AtomicPtr<Hook> = AtomicPtr::new(null_mut());

/// Whether any hook was ever added.
#[inline(always)]
pub(crate) fn any() -> bool {
    !HOOKS.load(Ordering::Relaxed).is_null()
}

/// Instances wearing `class_tag` print their block through `body`,
/// and as `cut[..cut_len]` past the depth limit (at any depth when
/// `cut_len` is 0).
///
/// # Safety
/// `cut[..cut_len]` is readable for the rest of the process.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_struct_inspect_hook_add(
    class_tag: u32,
    body: Body,
    cut: *const u8,
    cut_len: usize,
) {
    let cut = if cut_len == 0 {
        &[][..]
    } else {
        unsafe { core::slice::from_raw_parts(cut, cut_len) }
    };
    let mut next = HOOKS.load(Ordering::Relaxed);
    let hook = Box::into_raw(Box::new(Hook {
        next,
        class_tag,
        body,
        cut,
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
    indent: u32,
) -> i32 {
    match find(class_tag) {
        Some(hook) => {
            unsafe { (hook.body)(cell, indent) };
            1
        }
        None => 0,
    }
}

/// The hook added for `class_tag`.
fn find(class_tag: u32) -> Option<&'static Hook> {
    let mut hook = HOOKS.load(Ordering::Acquire);
    // SAFETY: a node is written once, before it is published, and
    // lives for the rest of the process
    while let Some(h) = unsafe { hook.as_ref() } {
        if h.class_tag == class_tag {
            return Some(h);
        }
        hook = h.next;
    }
    None
}

/// Whether the class of the `Tag::Obj` cell `cell` has a hook, and if
/// so what the instance prints as past the printer's depth limit:
/// `*cut` and `*cut_len` are set, `*cut_len` to 0 for an instance
/// that prints its block at any depth.
///
/// # Safety
/// `cell` is a live `Tag::Obj` cell; `cut` and `cut_len` are writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_struct_inspect_hooked(
    cell: *const c_void,
    cut: *mut *const u8,
    cut_len: *mut usize,
) -> i32 {
    if !any() {
        return 0;
    }
    let class_tag = unsafe {
        cell.cast::<u8>()
            .add(torajs_abi::obj::CLASS_TAG_OFF)
            .cast::<u32>()
            .read()
    };
    let Some(hook) = find(class_tag) else {
        return 0;
    };
    unsafe {
        cut.write(hook.cut.as_ptr());
        cut_len.write(hook.cut.len());
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::sync::atomic::AtomicU32;

    static SEEN: AtomicU32 = AtomicU32::new(0);

    unsafe extern "C" fn seen(_cell: *const c_void, _indent: u32) {
        SEEN.fetch_add(1, Ordering::Relaxed);
    }

    #[test]
    fn a_hook_answers_for_its_class_tag_only() {
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 7, 0) },
            0
        );
        unsafe { __torajs_struct_inspect_hook_add(7, seen, b"[X ...]".as_ptr(), 7) };
        unsafe { __torajs_struct_inspect_hook_add(9, seen, core::ptr::null(), 0) };
        assert!(any());
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 7, 0) },
            1
        );
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 8, 0) },
            0
        );
        assert_eq!(
            unsafe { __torajs_struct_inspect_hook_run(null_mut(), 9, 0) },
            1
        );
        assert_eq!(SEEN.load(Ordering::Relaxed), 2);
        assert_eq!(find(7).map(|h| h.cut), Some(&b"[X ...]"[..]));
        assert_eq!(find(9).map(|h| h.cut.len()), Some(0));
    }

    unsafe extern "C" fn quiet(_cell: *const c_void, _indent: u32) {}

    #[test]
    fn hooks_added_at_once_from_many_threads_are_all_kept() {
        let threads: Vec<_> = (0..8u32)
            .map(|t| {
                std::thread::spawn(move || {
                    for i in 0..200 {
                        let tag = 1_000 + t * 200 + i;
                        unsafe {
                            __torajs_struct_inspect_hook_add(tag, quiet, core::ptr::null(), 0)
                        };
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

#![allow(dead_code)] // each test file uses a different part

use std::alloc::Layout;
use std::sync::atomic::{AtomicIsize, AtomicUsize, Ordering};

use torajs_msg::Arena;

/// The system allocator with live-block and live-byte counts, and an
/// optional budget of successful allocations after which it fails.
#[derive(Debug, Default)]
pub struct TestArena {
    pub live_blocks: AtomicIsize,
    pub live_bytes: AtomicIsize,
    pub allocs: AtomicUsize,
    pub fail_after: Option<usize>,
}

impl TestArena {
    pub fn failing_after(n: usize) -> TestArena {
        TestArena {
            fail_after: Some(n),
            ..TestArena::default()
        }
    }

    pub fn live(&self) -> (isize, isize) {
        (
            self.live_blocks.load(Ordering::SeqCst),
            self.live_bytes.load(Ordering::SeqCst),
        )
    }
}

// SAFETY: forwards to the system allocator, which meets the contract.
unsafe impl Arena for TestArena {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let n = self.allocs.fetch_add(1, Ordering::SeqCst);
        if self.fail_after.is_some_and(|max| n >= max) {
            return std::ptr::null_mut();
        }
        self.live_blocks.fetch_add(1, Ordering::SeqCst);
        self.live_bytes
            .fetch_add(layout.size() as isize, Ordering::SeqCst);
        // SAFETY: the caller passes a non-zero size.
        unsafe { std::alloc::alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        self.live_blocks.fetch_sub(1, Ordering::SeqCst);
        self.live_bytes
            .fetch_sub(layout.size() as isize, Ordering::SeqCst);
        // SAFETY: the caller passes a block from `alloc` with its layout.
        unsafe { std::alloc::dealloc(ptr, layout) }
    }
}

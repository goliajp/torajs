//! POSIX thread-specific data keys for the static Linux target, where no
//! libc provides them.
//!
//! std is the one user. A `thread_local!` whose value needs dropping
//! registers that drop in a per-thread list and sets a value under one
//! key whose destructor runs the list; std builds the key lazily, with
//! no destructor-registration call of the platform's own to prefer, as
//! on musl. So the keys are what makes such a variable's drop run when
//! its thread exits, and a thread's exit is the one place
//! [`Values::run_destructors`] is called from.
//!
//! [`Keys`] is per process and [`Values`] per thread. A key number is
//! handed out once and never again, even after the key is deleted: a
//! value some thread still holds under a deleted key then never reads
//! as a later key's value, which reusing numbers would need every
//! thread's values cleared at the delete to prevent.

use core::cell::Cell;
use core::ffi::c_void;
use core::ptr::null_mut;
use core::sync::atomic::{AtomicUsize, Ordering};

/// How many keys a process can create. std makes one for its list of
/// thread-local drops, and a second only when two threads race to make
/// the first. 128 is musl's `PTHREAD_KEYS_MAX` and POSIX's
/// `_POSIX_THREAD_KEYS_MAX`; as key numbers are never reused, it is also
/// how many keys a process can create over its whole life.
pub const KEYS: usize = 128;

/// How many passes a thread's exit makes over its values while a
/// destructor sets a value again: the least POSIX lets
/// `PTHREAD_DESTRUCTOR_ITERATIONS` be.
pub const DESTRUCTOR_ITERATIONS: usize = 4;

/// A key's destructor, called with the value the exiting thread held.
pub type Destructor = unsafe extern "C" fn(*mut c_void);

// a slot is FREE before its key is created and after it is deleted,
// NO_DESTRUCTOR for a live key without one, and otherwise holds the
// destructor's address, which is neither
const FREE: usize = 0;
const NO_DESTRUCTOR: usize = 1;

/// Why a key call failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyError {
    /// Every key number has been handed out.
    Exhausted,
    /// The number names no live key.
    Invalid,
}

impl KeyError {
    /// The `errno` POSIX gives this failure: `EAGAIN` or `EINVAL`
    /// (the same numbers on every Linux architecture torajs targets).
    pub const fn errno(self) -> i32 {
        match self {
            Self::Exhausted => 11,
            Self::Invalid => 22,
        }
    }
}

/// The process's keys.
pub struct Keys {
    next: AtomicUsize,
    slots: [AtomicUsize; KEYS],
}

impl Default for Keys {
    fn default() -> Self {
        Self::new()
    }
}

impl Keys {
    pub const fn new() -> Self {
        Self {
            next: AtomicUsize::new(0),
            slots: [const { AtomicUsize::new(FREE) }; KEYS],
        }
    }

    /// A new key, numbered from 1: std takes 0 for "not created yet".
    pub fn create(&self, destructor: Option<Destructor>) -> Result<u32, KeyError> {
        // a failed call moves `next` past KEYS too, which no later call
        // can bring back below
        let i = self.next.fetch_add(1, Ordering::Relaxed);
        if i >= KEYS {
            return Err(KeyError::Exhausted);
        }
        self.slots[i].store(
            destructor.map_or(NO_DESTRUCTOR, |f| f as usize),
            Ordering::Release,
        );
        Ok(i as u32 + 1)
    }

    /// Ends `key`. Its destructor no longer runs at a thread's exit.
    pub fn delete(&self, key: u32) -> Result<(), KeyError> {
        let i = self.index(key)?;
        self.slots[i].store(FREE, Ordering::Release);
        Ok(())
    }

    fn index(&self, key: u32) -> Result<usize, KeyError> {
        let i = (key as usize).wrapping_sub(1);
        match self.slots.get(i) {
            Some(slot) if slot.load(Ordering::Acquire) != FREE => Ok(i),
            _ => Err(KeyError::Invalid),
        }
    }

    fn destructor(&self, i: usize) -> Option<Destructor> {
        match self.slots[i].load(Ordering::Acquire) {
            FREE | NO_DESTRUCTOR => None,
            // SAFETY: a slot holding neither marker holds the address
            // `create` stored from a `Destructor`
            addr => Some(unsafe { core::mem::transmute::<usize, Destructor>(addr) }),
        }
    }
}

/// One thread's values, one per key; all null in a new thread.
pub struct Values([Cell<*mut c_void>; KEYS]);

impl Default for Values {
    fn default() -> Self {
        Self::new()
    }
}

impl Values {
    pub const fn new() -> Self {
        Self([const { Cell::new(null_mut()) }; KEYS])
    }

    pub fn set(&self, keys: &Keys, key: u32, value: *mut c_void) -> Result<(), KeyError> {
        let i = keys.index(key)?;
        self.0[i].set(value);
        Ok(())
    }

    /// The value under `key`; null for a key that is not live.
    pub fn get(&self, keys: &Keys, key: u32) -> *mut c_void {
        keys.index(key).map_or(null_mut(), |i| self.0[i].get())
    }

    /// What a thread's exit does with its values, as POSIX specifies:
    /// each non-null value under a key with a destructor is cleared and
    /// the destructor called with it, in key order; while a destructor
    /// has set such a value again, another pass, up to
    /// [`DESTRUCTOR_ITERATIONS`] in all.
    ///
    /// # Safety
    ///
    /// Each value is one its key's destructor may be called with, and
    /// the thread runs no other code after this that reads them.
    pub unsafe fn run_destructors(&self, keys: &Keys) {
        for _ in 0..DESTRUCTOR_ITERATIONS {
            let mut ran = false;
            for (i, value) in self.0.iter().enumerate() {
                let Some(destructor) = keys.destructor(i) else {
                    continue;
                };
                let old = value.replace(null_mut());
                if !old.is_null() {
                    unsafe { destructor(old) };
                    ran = true;
                }
            }
            if !ran {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests;

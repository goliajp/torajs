//! The libSystem calls the loader makes, declared by hand.

use std::ffi::{CStr, c_char, c_int, c_void};

use crate::libsystem::ColdFn;

pub const PROT_NONE: c_int = 0;
pub const PROT_READ: c_int = 1;
pub const PROT_WRITE: c_int = 2;
pub const PROT_EXEC: c_int = 4;
pub const MAP_PRIVATE: c_int = 0x2;
pub const MAP_FIXED: c_int = 0x10;
pub const MAP_JIT: c_int = 0x800;
pub const MAP_ANON: c_int = 0x1000;
pub const O_RDONLY: c_int = 0;

pub const SIGBUS: c_int = 10;
pub const SIGSEGV: c_int = 11;
pub const SIGPIPE: c_int = 13;
pub const SS_DISABLE: c_int = 4;

pub const RTLD_NOW: c_int = 0x2;
pub const RTLD_GLOBAL: c_int = 0x8;
pub const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

/// `struct sigaction` as libSystem declares it on arm64.
#[repr(C)]
pub struct SigAction {
    pub handler: usize,
    pub mask: u32,
    pub flags: c_int,
}

/// `stack_t`.
#[repr(C)]
pub struct StackT {
    pub sp: *mut c_void,
    pub size: usize,
    pub flags: c_int,
}

pub const SIG_DFL: usize = 0;

unsafe extern "C" {
    pub fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        off: i64,
    ) -> *mut c_void;
    pub fn munmap(addr: *mut c_void, len: usize) -> c_int;
    pub fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
    pub fn open(path: *const c_char, flags: c_int, ...) -> c_int;
    pub fn close(fd: c_int) -> c_int;
    pub fn sigaction(sig: c_int, act: *const SigAction, old: *mut SigAction) -> c_int;
    pub fn sigaltstack(ss: *const StackT, old: *mut StackT) -> c_int;
    pub fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    pub fn _NSGetEnviron() -> *mut *const *const c_char;
    pub fn _NSGetExecutablePath(buf: *mut c_char, size: *mut u32) -> c_int;
    #[link_name = "_mh_execute_header"]
    pub static MH_EXECUTE_HEADER: u8;
}

/// libSystem functions only the loader calls, as `unsafe fn`s of their
/// C signatures. tr's link does not bind them (every bind costs every
/// tr process a lookup at launch): each is looked up on its first call
/// ([`ColdFn`]).
macro_rules! cold_libsystem {
    ($(pub fn $name:ident($($arg:ident: $ty:ty),*) $(-> $ret:ty)?;)*) => {$(
        pub unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
            static F: ColdFn = ColdFn::new(
                match CStr::from_bytes_with_nul(concat!(stringify!($name), "\0").as_bytes()) {
                    Ok(c) => c,
                    Err(_) => panic!("a function name holds no NUL"),
                },
            );
            // SAFETY: the libSystem function of this name has this C signature
            let f: unsafe extern "C" fn($($ty),*) $(-> $ret)? =
                unsafe { std::mem::transmute(F.get()) };
            // SAFETY: the caller upholds the function's own contract
            unsafe { f($($arg),*) }
        }
    )*};
}

cold_libsystem! {
    pub fn pthread_jit_write_protect_np(enabled: c_int);
    pub fn sys_icache_invalidate(start: *mut c_void, len: usize);
    pub fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    pub fn pthread_key_create(key: *mut usize, dtor: Option<unsafe extern "C" fn(*mut u8)>) -> c_int;
    pub fn pthread_setspecific(key: usize, value: *const u8) -> c_int;
}

/// `mmap`'s failure value.
pub fn failed(p: *mut c_void) -> bool {
    p as isize == -1
}

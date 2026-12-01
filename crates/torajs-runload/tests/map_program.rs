//! `map_program` places a hand-built program in a reserved window: the
//! entry runs and returns its value, and the text pages end up
//! read-execute, never writable.

#![cfg(all(target_os = "macos", target_arch = "aarch64"))]

use std::ffi::{c_int, c_void};

use torajs_link::format::{MachO, ObjectFormat};
use torajs_macho::load_command::LC_MAIN;
use torajs_macho::segment::LC_SEGMENT_64;
use torajs_runload::Placement;
use torajs_runload::image::PROGRAM_WINDOW;
use torajs_runload::program::map_program;

const PROT_NONE: c_int = 0;
const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const PROT_EXEC: c_int = 4;
const MAP_PRIVATE: c_int = 0x2;
const MAP_ANON: c_int = 0x1000;
const VM_REGION_BASIC_INFO_64: c_int = 9;
const VM_REGION_BASIC_INFO_COUNT_64: u32 = 9;

unsafe extern "C" {
    fn mmap(
        addr: *mut c_void,
        len: usize,
        prot: c_int,
        flags: c_int,
        fd: c_int,
        off: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, len: usize) -> c_int;
    static mach_task_self_: u32;
    fn mach_vm_region(
        task: u32,
        address: *mut u64,
        size: *mut u64,
        flavor: c_int,
        info: *mut u32,
        count: *mut u32,
        object_name: *mut u32,
    ) -> c_int;
}

const TEXT_VMSIZE: u64 = 0x4000;
/// `mov x0, #42` then `ret`.
const CODE: [u32; 2] = [0xD280_0540, 0xD65F_03C0];

fn put_u32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}

fn put_u64(b: &mut Vec<u8>, v: u64) {
    b.extend_from_slice(&v.to_le_bytes());
}

/// An `MH_EXECUTE` stream with one `__TEXT` segment (header, load
/// commands and code, read-execute) and an `LC_MAIN` naming the code.
fn tiny_program() -> Vec<u8> {
    const SEGMENT_SIZE: u32 = 72;
    const MAIN_SIZE: u32 = 24;
    let code_off = u64::from(32 + SEGMENT_SIZE + MAIN_SIZE);
    let file_size = code_off + 4 * CODE.len() as u64;
    let mut b = Vec::new();
    for v in [
        0xFEED_FACF,
        0x0100_000C,
        0,
        2,
        2,
        SEGMENT_SIZE + MAIN_SIZE,
        0,
        0,
    ] {
        put_u32(&mut b, v);
    }
    put_u32(&mut b, LC_SEGMENT_64);
    put_u32(&mut b, SEGMENT_SIZE);
    b.extend_from_slice(b"__TEXT\0\0\0\0\0\0\0\0\0\0");
    for v in [MachO::IMAGE_BASE, TEXT_VMSIZE, 0, file_size] {
        put_u64(&mut b, v);
    }
    let rx = (PROT_READ | PROT_EXEC) as u32;
    for v in [rx, rx, 0, 0] {
        put_u32(&mut b, v);
    }
    put_u32(&mut b, LC_MAIN);
    put_u32(&mut b, MAIN_SIZE);
    put_u64(&mut b, code_off);
    put_u64(&mut b, 0);
    for w in CODE {
        put_u32(&mut b, w);
    }
    assert_eq!(b.len() as u64, file_size);
    b
}

/// The current protection of the region holding `addr`.
fn protection(addr: u64) -> c_int {
    let (mut at, mut size, mut object) = (addr, 0u64, 0u32);
    let mut info = [0u32; VM_REGION_BASIC_INFO_COUNT_64 as usize];
    let mut count = VM_REGION_BASIC_INFO_COUNT_64;
    // SAFETY: every out pointer is a live local; `info` holds the count words the
    // flavor writes
    let kr = unsafe {
        mach_vm_region(
            mach_task_self_,
            &mut at,
            &mut size,
            VM_REGION_BASIC_INFO_64,
            info.as_mut_ptr(),
            &mut count,
            &mut object,
        )
    };
    assert_eq!(kr, 0, "mach_vm_region");
    assert!(at <= addr && addr < at + size, "region holds the address");
    // `protection` is the first field of `vm_region_basic_info_64`
    info[0] as c_int
}

#[test]
fn maps_runs_and_leaves_text_unwritable() {
    let len = PROGRAM_WINDOW as usize;
    // SAFETY: no MAP_FIXED, so the kernel picks free address space
    let p = unsafe {
        mmap(
            std::ptr::null_mut(),
            len,
            PROT_NONE,
            MAP_PRIVATE | MAP_ANON,
            -1,
            0,
        )
    };
    assert_ne!(p as isize, -1, "reserve");
    let at = Placement {
        program_at: p as u64,
        image_at: p as u64 + PROGRAM_WINDOW,
    };
    let prog = tiny_program();
    // SAFETY: the window was reserved just above and nothing else maps into it
    let entry = unsafe { map_program(&prog, &at) }.expect("map_program");

    let prot = protection(at.program_at);
    assert_eq!(prot & PROT_WRITE, 0, "text is not writable");
    assert_eq!(prot, PROT_READ | PROT_EXEC);

    // SAFETY: `entry` is the placed `mov x0, #42; ret`, made executable by `map_program`
    let f: extern "C" fn() -> u64 = unsafe { std::mem::transmute(entry) };
    assert_eq!(f(), 42);
    // SAFETY: the reservation made above, which nothing uses any more
    assert_eq!(unsafe { munmap(p, len) }, 0);
}

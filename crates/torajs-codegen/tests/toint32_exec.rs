//! `FpToInt32` on a core without FEAT_JSCVT, executed: a function that
//! converts its f64 argument is compiled for the Armv8.0 baseline, put
//! in executable memory and called on edge values and on random bit
//! patterns, against ToInt32 (ECMA-262 7.1.6) computed here. A Mac
//! build always takes `fjcvtzs`, so this is where its fallback runs
//! there.

#![cfg(all(target_arch = "aarch64", any(target_os = "macos", target_os = "linux")))]

use std::ffi::{c_int, c_void};
use torajs_codegen::isa::Arm64;
use torajs_core::ssa::{Function, InstKind, Operand, Terminator, Type};

/// ToInt32: truncate, then reduce modulo 2^32 into the int32 range.
fn to_int32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    // the remainder of an integer-valued f64 is exact
    x.trunc().rem_euclid(4_294_967_296.0) as u32 as i32
}

/// `fn(a: f64) -> i64 { a | 0 }` compiled on its own, which assumes no
/// optional instruction.
fn conversion() -> Vec<u8> {
    let mut f = Function::new("t", Type::I64);
    let a = f.add_param(Type::F64, "a");
    let b = f.add_block();
    let r = f.append_inst(b, InstKind::FpToInt32(Operand::Value(a)), Type::I64, None);
    f.set_term(b, Terminator::Ret(Some(Operand::Value(r))));
    let c = Arm64::compile_function(&f);
    assert!(c.relocs.is_empty(), "the conversion calls nothing");
    let words: Vec<u32> = c
        .bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    // no fjcvtzs, and the fcvtzs that replaces it
    assert!(!words.iter().any(|w| w & 0xFFFF_FC00 == 0x1E7E_0000));
    assert!(words.iter().any(|w| w & 0xFFFF_FC00 == 0x9E78_0000));
    c.bytes
}

const PROT_READ: c_int = 1;
const PROT_WRITE: c_int = 2;
const PROT_EXEC: c_int = 4;
const MAP_PRIVATE: c_int = 2;
#[cfg(target_os = "macos")]
const MAP_ANON: c_int = 0x1000;
#[cfg(target_os = "linux")]
const MAP_ANON: c_int = 0x20;
const LEN: usize = 1 << 16;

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
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
    fn sys_icache_invalidate(start: *mut c_void, len: usize);
}

#[cfg(target_os = "linux")]
unsafe extern "C" {
    fn mprotect(addr: *mut c_void, len: usize, prot: c_int) -> c_int;
}

/// `code` mapped readable and executable, unmapped on drop.
struct Exec(*mut c_void);

impl Exec {
    fn new(code: &[u8]) -> Exec {
        assert!(code.len() <= LEN);
        #[cfg(target_os = "macos")]
        let prot = PROT_READ | PROT_WRITE;
        #[cfg(target_os = "linux")]
        let prot = PROT_READ | PROT_WRITE;
        let p = unsafe {
            mmap(
                std::ptr::null_mut(),
                LEN,
                prot,
                MAP_PRIVATE | MAP_ANON,
                -1,
                0,
            )
        };
        assert_ne!(p as isize, -1, "mmap failed");
        #[cfg(target_os = "macos")]
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), p.cast::<u8>(), code.len());
            assert_eq!(
                mprotect(p, LEN, PROT_READ | PROT_EXEC),
                0,
                "mprotect failed"
            );
            sys_icache_invalidate(p, code.len());
        }
        #[cfg(target_os = "linux")]
        unsafe {
            std::ptr::copy_nonoverlapping(code.as_ptr(), p.cast::<u8>(), code.len());
            assert_eq!(
                mprotect(p, LEN, PROT_READ | PROT_EXEC),
                0,
                "mprotect failed"
            );
            // the data cache to the point of unification, then the
            // instruction cache invalidated over the same lines
            for off in (0..code.len()).step_by(4) {
                std::arch::asm!("dc cvau, {0}", in(reg) p.cast::<u8>().add(off));
            }
            std::arch::asm!("dsb ish");
            for off in (0..code.len()).step_by(4) {
                std::arch::asm!("ic ivau, {0}", in(reg) p.cast::<u8>().add(off));
            }
            std::arch::asm!("dsb ish", "isb");
        }
        Exec(p)
    }

    fn call(&self, x: f64) -> i64 {
        let f = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(f64) -> i64>(self.0) };
        f(x)
    }
}

impl Drop for Exec {
    fn drop(&mut self) {
        unsafe { munmap(self.0, LEN) };
    }
}

fn check(code: &Exec, x: f64) {
    let got = code.call(x);
    assert_eq!(
        got,
        i64::from(got as i32),
        "{x:e} ({:#x}): upper half",
        x.to_bits()
    );
    assert_eq!(got as i32, to_int32(x), "{x:e} ({:#x})", x.to_bits());
}

#[test]
fn the_fallback_agrees_with_toint32() {
    let code = Exec::new(&conversion());
    let p = |e: i32| 2f64.powi(e);
    let edges = [
        0.0,
        0.5,
        1.5,
        p(31) - 1.0,
        p(31),
        p(32),
        p(32) + 5.0,
        p(53) - 1.0,
        p(53),
        p(62) - 1024.0,
        p(62),
        p(62) + 1024.0,
        p(63),
        p(64),
        // the fraction field shifted by 31 and by 32
        p(83) + p(31),
        p(84) + p(32),
        p(85),
        1e20,
        1.5e25,
        3e25,
        f64::MAX,
        f64::MIN_POSITIVE,
        f64::from_bits(1),
        f64::INFINITY,
        f64::NAN,
    ];
    for e in edges {
        for x in [e, -e] {
            check(&code, x);
            // the neighbouring doubles on either side
            for bits in [x.to_bits().wrapping_sub(1), x.to_bits().wrapping_add(1)] {
                check(&code, f64::from_bits(bits));
            }
        }
    }
}

#[test]
fn the_fallback_agrees_with_toint32_on_random_doubles() {
    let code = Exec::new(&conversion());
    let mut s: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = || {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        s
    };
    for _ in 0..1 << 20 {
        // any bit pattern: NaNs, subnormals and the huge, mostly
        check(&code, f64::from_bits(next()));
        // an exponent from 2^20 to 2^100, around both the int32 range
        // and the 2^62 where the conversion leaves its fast path
        let r = next();
        let exp = 1023 + 20 + (r >> 52) % 81;
        check(
            &code,
            f64::from_bits((r & 0x800F_FFFF_FFFF_FFFF) | (exp << 52)),
        );
    }
}

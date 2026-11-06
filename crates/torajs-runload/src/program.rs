//! Placing the program: the `MH_EXECUTE` stream
//! [`torajs_link::rtlinked_program`] linked for the program window is
//! mapped there segment by segment, `__TEXT` into a `MAP_JIT` region,
//! and its chained fixups are applied the way dyld applies them.

use std::ffi::c_void;

use torajs_link::format::{MachO, ObjectFormat};
use torajs_link::macho::write::dyld_syms::DyldLib;
use torajs_macho::load_command::{LC_DYLD_CHAINED_FIXUPS, LC_MAIN};
use torajs_macho::segment::LC_SEGMENT_64;

use crate::image::{PROGRAM_WINDOW, Placement};
use crate::{LoadError, sys};

const DYLD_CHAINED_PTR_64_OFFSET: u16 = 6;
const DYLD_CHAINED_PTR_START_NONE: u16 = 0xFFFF;
const DYLD_CHAINED_IMPORT: u32 = 1;
const LIBCURL_ORDINAL: u32 = DyldLib::LibCurl.ordinal() as u32;

fn bad(what: &'static str) -> LoadError {
    LoadError::Program(what)
}

fn u16_at(b: &[u8], at: usize) -> Result<u16, LoadError> {
    let w = b.get(at..at + 2).ok_or(bad("truncated"))?;
    Ok(u16::from_le_bytes(w.try_into().unwrap()))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, LoadError> {
    let w = b.get(at..at + 4).ok_or(bad("truncated"))?;
    Ok(u32::from_le_bytes(w.try_into().unwrap()))
}

fn u64_at(b: &[u8], at: usize) -> Result<u64, LoadError> {
    let w = b.get(at..at + 8).ok_or(bad("truncated"))?;
    Ok(u64::from_le_bytes(w.try_into().unwrap()))
}

struct Segment {
    text: bool,
    /// Offset from the program's first byte.
    vm_off: u64,
    vm_size: u64,
    file_off: u64,
    file_size: u64,
    prot: i32,
}

struct Commands {
    segments: Vec<Segment>,
    entry_off: u64,
    fixups: Option<(usize, usize)>,
}

/// The segments the loader maps (`__PAGEZERO` and `__LINKEDIT` are
/// not), the entry offset and the chained-fixups blob.
fn commands(m: &[u8]) -> Result<Commands, LoadError> {
    let ncmds = u32_at(m, 16)?;
    let mut lc = 32usize;
    let mut out = Commands {
        segments: Vec::new(),
        entry_off: 0,
        fixups: None,
    };
    for _ in 0..ncmds {
        let (cmd, size) = (u32_at(m, lc)?, u32_at(m, lc + 4)? as usize);
        let name = m.get(lc + 8..lc + 24).ok_or(bad("truncated"))?;
        let vmaddr = if cmd == LC_SEGMENT_64 {
            u64_at(m, lc + 24)?
        } else {
            0
        };
        let mapped = !name.starts_with(b"__PAGEZERO\0") && !name.starts_with(b"__LINKEDIT\0");
        if cmd == LC_SEGMENT_64 && mapped && u64_at(m, lc + 32)? != 0 {
            out.segments.push(Segment {
                text: name.starts_with(b"__TEXT\0"),
                vm_off: vmaddr
                    .checked_sub(MachO::IMAGE_BASE)
                    .ok_or(bad("segment"))?,
                vm_size: u64_at(m, lc + 32)?,
                file_off: u64_at(m, lc + 40)?,
                file_size: u64_at(m, lc + 48)?,
                prot: u32_at(m, lc + 60)? as i32,
            });
        } else if cmd == LC_MAIN {
            out.entry_off = u64_at(m, lc + 8)?;
        } else if cmd == LC_DYLD_CHAINED_FIXUPS {
            let off = u32_at(m, lc + 8)? as usize;
            out.fixups = Some((off, u32_at(m, lc + 12)? as usize));
        }
        lc += size;
    }
    Ok(out)
}

/// Map one segment and copy its file bytes. `__TEXT` goes into a
/// `MAP_JIT` region, which `mmap` places only at a hint, so that part
/// of the reservation is released first.
unsafe fn map_segment(m: &[u8], at: u64, s: &Segment) -> Result<(), LoadError> {
    let addr = (at + s.vm_off) as *mut c_void;
    let len = s.vm_size as usize;
    let rw = sys::PROT_READ | sys::PROT_WRITE;
    let p = if s.text {
        // SAFETY: `map_program` checked the segment ends inside the program window, part
        // of this run's reservation that nothing else maps into
        unsafe { sys::munmap(addr, len) };
        let flags = sys::MAP_PRIVATE | sys::MAP_ANON | sys::MAP_JIT;
        // SAFETY: no MAP_FIXED, so nothing else is replaced; the address is checked below
        unsafe { sys::mmap(addr, len, rw | sys::PROT_EXEC, flags, -1, 0) }
    } else {
        let flags = sys::MAP_PRIVATE | sys::MAP_ANON | sys::MAP_FIXED;
        // SAFETY: MAP_FIXED over the program window only, as for the text above
        unsafe { sys::mmap(addr, len, rw, flags, -1, 0) }
    };
    if sys::failed(p) {
        return Err(LoadError::Os(
            "map program",
            std::io::Error::last_os_error(),
        ));
    }
    if p != addr {
        return Err(LoadError::Misplaced("program text"));
    }
    let (off, n) = (s.file_off as usize, s.file_size as usize);
    let bytes = m.get(off..off + n).ok_or(bad("segment bytes"))?;
    // SAFETY: `addr` is the writable mapping just made, `vm_size` long; the stream is
    // the program link tr just produced, whose segments' `file_size` never
    // exceeds `vm_size`
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr.cast(), n) };
    Ok(())
}

/// The address an import of the program binds to. The program's
/// runtime names resolve into the image at link time, so what is left
/// is libSystem (or libcurl) symbols the image itself never imports.
fn import_addr(
    blob: &[u8],
    imports_off: usize,
    syms_off: usize,
    i: usize,
) -> Result<u64, LoadError> {
    let entry = u32_at(blob, imports_off + 4 * i)?;
    let name_off = syms_off + (entry >> 9) as usize;
    let tail = blob.get(name_off..).ok_or(bad("import name"))?;
    let end = tail
        .iter()
        .position(|b| *b == 0)
        .ok_or(bad("import name"))?;
    let name = &tail[..=end];
    let c_name = name.strip_prefix(b"_").ok_or(bad("import name"))?;
    let handle = if entry & 0xFF == LIBCURL_ORDINAL {
        // SAFETY: the path is a NUL-terminated literal
        unsafe { sys::dlopen(c"/usr/lib/libcurl.4.dylib".as_ptr(), sys::RTLD_NOW) }
    } else {
        sys::RTLD_DEFAULT
    };
    // SAFETY: `c_name` ends at the NUL found above; `handle` is a dlopen handle or
    // RTLD_DEFAULT
    let addr = unsafe { sys::dlsym(handle, c_name.as_ptr().cast()) } as u64;
    if addr == 0 {
        return Err(bad("unresolved import"));
    }
    Ok(addr)
}

/// Walk every chain of the `DYLD_CHAINED_PTR_64_OFFSET` blob and write
/// each slot's final value.
///
/// # Safety
///
/// Every segment the blob names is mapped writable at `at`.
unsafe fn apply_fixups(blob: &[u8], at: u64) -> Result<(), LoadError> {
    if u32_at(blob, 20)? != DYLD_CHAINED_IMPORT {
        return Err(bad("imports format"));
    }
    let starts = u32_at(blob, 4)? as usize;
    let (imports, syms) = (u32_at(blob, 8)? as usize, u32_at(blob, 12)? as usize);
    for seg in 0..u32_at(blob, starts)? as usize {
        let info = u32_at(blob, starts + 4 + 4 * seg)? as usize;
        if info == 0 {
            continue;
        }
        let s = starts + info;
        let page_size = u64::from(u16_at(blob, s + 4)?);
        if u16_at(blob, s + 6)? != DYLD_CHAINED_PTR_64_OFFSET {
            return Err(bad("pointer format"));
        }
        let seg_off = u64_at(blob, s + 8)?;
        for page in 0..u16_at(blob, s + 20)? as u64 {
            let start = u16_at(blob, s + 22 + 2 * page as usize)?;
            if start == DYLD_CHAINED_PTR_START_NONE {
                continue;
            }
            let mut slot = (at + seg_off + page * page_size + u64::from(start)) as *mut u64;
            loop {
                // SAFETY: each chain starts at a slot of a page of a segment the blob names, and
                // each `next` stays in that page, all mapped writable at `at` (the caller's
                // contract); the blob is the one tr's own link wrote for that layout
                let v = unsafe { slot.read() };
                let next = (v >> 51) & 0xFFF;
                let value = if v >> 63 == 1 {
                    let addend = (v >> 24) & 0xFF;
                    import_addr(blob, imports, syms, (v & 0xFF_FFFF) as usize)? + addend
                } else {
                    ((v >> 36) & 0xFF) << 56 | (at + (v & 0xF_FFFF_FFFF))
                };
                unsafe { slot.write(value) };
                if next == 0 {
                    break;
                }
                slot = unsafe { slot.byte_add(4 * next as usize) };
            }
        }
    }
    Ok(())
}

/// Map the program `m` (linked for `at.program_at`), apply its fixups
/// and return its entry point.
///
/// # Safety
///
/// `at` came from [`crate::image::reserve`] and the window is still
/// unused; only this thread runs code that maps memory meanwhile.
pub unsafe fn map_program(m: &[u8], at: &Placement) -> Result<u64, LoadError> {
    let cmds = commands(m)?;
    let end = cmds
        .segments
        .iter()
        .map(|s| s.vm_off + s.vm_size)
        .max()
        .unwrap_or(0);
    if end > PROGRAM_WINDOW {
        return Err(LoadError::TooLarge(end));
    }
    let base = at.program_at;
    // this thread writes the MAP_JIT text until the protect below
    // SAFETY: this only switches this thread's view of MAP_JIT pages to writable
    unsafe { sys::pthread_jit_write_protect_np(0) };
    let placed = cmds
        .segments
        .iter()
        // SAFETY: every segment ends inside the window (checked above), which
        // the caller reserved and leaves unused
        .try_for_each(|s| unsafe { map_segment(m, base, s) })
        .and_then(|()| match cmds.fixups {
            Some((off, len)) => {
                let blob = m.get(off..off + len).ok_or(bad("fixups"))?;
                // SAFETY: every segment was mapped writable at `base` just
                // before, and tr's own link puts chains only in those
                unsafe { apply_fixups(blob, base) }
            }
            None => Ok(()),
        });
    // SAFETY: back to executable for this thread, whatever the placing returned
    unsafe { sys::pthread_jit_write_protect_np(1) };
    placed?;
    for s in &cmds.segments {
        let addr = (base + s.vm_off) as *mut c_void;
        if s.text {
            // SAFETY: the text segment was mapped at `addr` for `vm_size` bytes above
            unsafe { sys::sys_icache_invalidate(addr, s.vm_size as usize) };
        } else if s.prot & sys::PROT_WRITE == 0
            // SAFETY: the segment was mapped at `addr` for `vm_size` bytes above
            && unsafe { sys::mprotect(addr, s.vm_size as usize, s.prot) } != 0
        {
            return Err(LoadError::Os(
                "protect program",
                std::io::Error::last_os_error(),
            ));
        }
    }
    Ok(base + cmds.entry_off)
}

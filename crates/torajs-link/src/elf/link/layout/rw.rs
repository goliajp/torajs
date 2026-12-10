//! `.data`: the members' data sections, the thread control block with
//! the main thread's thread-local block, then the zero-filled tail.
//!
//! The block sits where the instruction set's TLS variant puts it
//! relative to the thread pointer, the thread control block's address:
//! AArch64 (variant I) right after the 16-byte control block, the
//! block's initialised part ending the file bytes; x86-64 (variant II)
//! right before it, the block rounded up to its alignment ending at the
//! thread pointer. The x86-64 control block is zero-filled: `_start`
//! writes its first word, the thread pointer itself.

use std::collections::HashMap;

use super::ro::RoPart;
use super::{Placed, Seg, TextPart, TlsInfo, align_up, place_kind, tls_align};
use crate::elf::link::pool::Pool;
use crate::elf::link::reach::Live;
use crate::elf::read::member_obj::ElfMachine;
use crate::format::{Elf64, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::member_record::SectionKind;
use crate::resolve::SymTable;
use crate::user_data_globals_layout::{
    UserDataGlobalsLayout, apply_user_data_global_overrides, compute_user_data_globals_layout,
};

/// What `.data` holds, and where.
pub(super) struct RwPart<'a> {
    pub(super) vaddr: u64,
    pub(super) file_len: u64,
    pub(super) memsz: u64,
    pub(super) tcb_vaddr: u64,
    pub(super) auxv_vaddr: u64,
    pub(super) tls: Option<TlsInfo>,
    pub(super) commons: HashMap<&'a [u8], u64>,
    /// The user data globals and the auxiliary vector word.
    pub(super) syms: SymTable,
    pub(super) data_globals: UserDataGlobalsLayout,
}

/// The members' data, the thread control block and the main thread's
/// thread-local block, then the zero-filled tail.
pub(super) fn place_rw<'a>(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'a>,
    live: &Live<'a>,
    has_tls: bool,
    (text, ro): (&TextPart, &RoPart<'a>),
    sections: &mut HashMap<(u32, u32), Placed>,
) -> RwPart<'a> {
    let page = Elf64::PAGE;
    let vaddr = align_up(ro.vaddr + ro.len, page) + (text.len + ro.len) % page;
    let cur = place_kind(pool, live, SectionKind::Data, Seg::Rw, 0, 1, sections);
    let block = match cfg.format.machine {
        ElfMachine::Aarch64 => after_tcb(pool, live, cur, sections),
        ElfMachine::X86_64 => before_tcb(pool, live, cur, sections),
    };
    let file_len = block.file_len;
    let tls = has_tls.then_some(TlsInfo {
        tmpl_vaddr: vaddr + block.tmpl_off,
        ..block.info
    });
    let mut cur = place_kind(
        pool,
        live,
        SectionKind::Bss,
        Seg::Rw,
        block.end,
        1,
        sections,
    );
    let mut commons = HashMap::new();
    for &(name, size, align) in &live.commons {
        cur = align_up(cur, align);
        commons.insert(name, vaddr + cur);
        cur += size;
    }
    let data_globals = compute_user_data_globals_layout(&cfg.data_globals, vaddr + cur);
    if !cfg.data_globals.is_empty() {
        cur = data_globals.vaddr - vaddr + u64::from(data_globals.total_vmsize);
    }
    let auxv_vaddr = vaddr + align_up(cur, 8);
    let mut syms = SymTable::new();
    apply_user_data_global_overrides(&data_globals, &mut syms);
    syms.define(
        crate::resolve::Defined::Linker(crate::symbol::LinkerOwn::ElfAuxv),
        auxv_vaddr,
    );
    RwPart {
        vaddr,
        file_len,
        memsz: (auxv_vaddr - vaddr + 8).max(file_len),
        tcb_vaddr: vaddr + block.tcb_off,
        auxv_vaddr,
        tls,
        commons,
        syms,
        data_globals,
    }
}

/// The thread-local block and its control block, placed in `.data`.
struct Block {
    tcb_off: u64,
    tmpl_off: u64,
    /// The end of the initialised template, the file bytes' end.
    file_len: u64,
    /// The end of both blocks.
    end: u64,
    /// The block's sizes, alignment and thread-pointer offset;
    /// `tmpl_vaddr` is the caller's.
    info: TlsInfo,
}

/// Each live section of `kind` placed from `cur`; answers the end.
fn place_tls(
    pool: &Pool<'_>,
    live: &Live<'_>,
    kind: SectionKind,
    cur: u64,
    sections: &mut HashMap<(u32, u32), Placed>,
) -> u64 {
    place_kind(pool, live, kind, Seg::Rw, cur, 1, sections)
}

/// TLS variant I from `cur`: the 16-byte control block, then the block
/// at the control block's size rounded up to the block's alignment.
fn after_tcb(
    pool: &Pool<'_>,
    live: &Live<'_>,
    cur: u64,
    sections: &mut HashMap<(u32, u32), Placed>,
) -> Block {
    let align = tls_align(pool, live);
    let tp_off = align_up(16, align);
    let tcb_off = align_up(cur, align.max(16));
    let tmpl_off = tcb_off + tp_off;
    let file_len = place_tls(pool, live, SectionKind::TlsData, tmpl_off, sections);
    let end = place_tls(pool, live, SectionKind::TlsBss, file_len, sections);
    Block {
        tcb_off,
        tmpl_off,
        file_len,
        end,
        info: TlsInfo {
            tmpl_vaddr: 0,
            filesz: file_len - tmpl_off,
            memsz: end - tmpl_off,
            align,
            tp_off: tp_off as i64,
        },
    }
}

/// The x86-64 control block: the fixed words of musl's x86-64 `struct
/// pthread` that code may read through `fs`, `self` at `fs:0` (what a
/// `mov reg, fs:0` reads), then `dtv`, `prev`, `next`, `sysinfo`, and
/// the stack protector's canary at `fs:0x28`, which every function
/// built with a stack protector reads. Zero-filled past `self`: a zero
/// canary is a canary every check agrees on.
const X86_64_TCB_SIZE: u64 = 0x30;

/// TLS variant II from `cur`: the block on at least 16 bytes, its size
/// rounded up to that ending at the control block. The alignment
/// written for the block is that rounding, so the thread pointer is
/// where the psABI formula puts it.
fn before_tcb(
    pool: &Pool<'_>,
    live: &Live<'_>,
    cur: u64,
    sections: &mut HashMap<(u32, u32), Placed>,
) -> Block {
    let align = tls_align(pool, live).max(16);
    let tmpl_off = align_up(cur, align);
    let file_len = place_tls(pool, live, SectionKind::TlsData, tmpl_off, sections);
    let tls_end = place_tls(pool, live, SectionKind::TlsBss, file_len, sections);
    variant_ii(tmpl_off, file_len, tls_end, align)
}

/// [`before_tcb`]'s block of `align`, its template from `tmpl_off` to
/// `file_len` and its zero-filled part on to `tls_end`.
fn variant_ii(tmpl_off: u64, file_len: u64, tls_end: u64, align: u64) -> Block {
    let memsz = tls_end - tmpl_off;
    let size = align_up(memsz, align);
    let tcb_off = tmpl_off + size;
    Block {
        tcb_off,
        tmpl_off,
        file_len,
        end: tcb_off + X86_64_TCB_SIZE,
        info: TlsInfo {
            tmpl_vaddr: 0,
            filesz: file_len - tmpl_off,
            memsz,
            align,
            tp_off: -(size as i64),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{X86_64_TCB_SIZE, variant_ii};

    /// The canary word at `fs:0x28` lies inside the control block, past
    /// the template's file bytes (so the loader zero-fills it), and the
    /// zero-filled sections placed after the block start past it.
    #[test]
    fn the_x86_64_canary_slot_is_inside_the_zeroed_control_block() {
        const CANARY: u64 = 0x28;
        // no thread-locals; a template with a zero-filled tail; an
        // over-aligned one
        for (tmpl_off, file_len, tls_end, align) in [
            (0x40, 0x40, 0x40, 16),
            (0x40, 0x48, 0x61, 16),
            (0x80, 0x90, 0xa0, 64),
        ] {
            let b = variant_ii(tmpl_off, file_len, tls_end, align);
            assert_eq!(b.tcb_off, tmpl_off + b.info.memsz.next_multiple_of(align));
            assert_eq!(b.info.tp_off, tmpl_off as i64 - b.tcb_off as i64);
            assert!(b.tcb_off >= tls_end && b.tcb_off >= b.file_len);
            assert!(b.tcb_off + CANARY + 8 <= b.end);
            assert_eq!(b.end - b.tcb_off, X86_64_TCB_SIZE);
            assert_eq!(b.tcb_off % 16, 0);
        }
    }
}

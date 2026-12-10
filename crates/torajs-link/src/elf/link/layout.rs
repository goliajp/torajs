//! Where everything lands: three segments at rising addresses, each
//! page-congruent with where its bytes follow the previous segment's
//! in the file, so no page of padding is written.
//!
//! - `.text` (RX): the headers, `_start`, the user functions on the
//!   instruction set's function alignment ([`fn_align`]), then the
//!   members' text sections.
//! - `.rodata` (R): the members' read-only sections, the baked tables,
//!   the GOT, the constructor lists back to back in the order they run.
//! - `.data` (RW): the members' data sections; the main thread's
//!   thread-local block and its thread control block, the block after
//!   the control block on AArch64 (TLS variant I), before it on x86-64
//!   (variant II), its initialised part in the file; then the
//!   zero-filled tail: member bss, commons, the user data globals, the
//!   word `_start` keeps the auxiliary vector's address in.
//!
//! The main thread's thread-local block is laid out, not copied at
//! run time: its initialised bytes are the template's, written into
//! the file once, so `_start` only sets the thread pointer.

use std::collections::HashMap;

use super::pool::Pool;
use super::reach::{Live, SymKey};
use super::start::start_size;
use crate::elf::read::member_obj::ElfMachine;
use crate::format::{Elf64, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::member_record::SectionKind;
use crate::program_tables::ProgramTables;
use crate::resolve::SymTable;
use crate::user_data_globals_layout::UserDataGlobalsLayout;
use torajs_elf::{Elf64Ehdr, Elf64Phdr};

mod ro;
mod rw;

use ro::place_ro;
use rw::place_rw;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seg {
    Text,
    Ro,
    Rw,
}

/// A position inside a segment's memory image.
#[derive(Debug, Clone, Copy)]
pub struct Placed {
    pub seg: Seg,
    pub off: u64,
}

/// The main thread's thread-local block.
#[derive(Debug, Clone, Copy)]
pub struct TlsInfo {
    /// Address of the initialised template (the `PT_TLS` segment).
    pub tmpl_vaddr: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub align: u64,
    /// Where the block starts, counted from the thread pointer. AAELF64
    /// TLS variant I: past the 16-byte thread control block rounded up
    /// to the block's alignment. x86-64 TLS variant II: the block, its
    /// size rounded up to its alignment, ends at the thread pointer, so
    /// this is minus that size.
    pub tp_off: i64,
}

pub struct Layout<'a> {
    pub text_vaddr: u64,
    pub ro_vaddr: u64,
    pub rw_vaddr: u64,
    pub text_len: u64,
    pub ro_len: u64,
    pub rw_file_len: u64,
    pub rw_memsz: u64,
    pub start_off: u64,
    /// One per `cfg.funcs`; 0 for a function without bytes.
    pub fn_vaddrs: Vec<u64>,
    pub fn_offs: Vec<Option<u64>>,
    pub sections: HashMap<(u32, u32), Placed>,
    pub tables: ProgramTables,
    pub tables_off: u64,
    pub got_off: u64,
    /// Slot index per GOT key.
    pub got: HashMap<(SymKey<'a>, i64), u64>,
    /// `[start, end)` of the constructor lists, in the order they run.
    pub ctors: (u64, u64),
    pub tcb_vaddr: u64,
    /// The word `_start` stores the auxiliary vector's address in.
    pub auxv_vaddr: u64,
    pub tls: Option<TlsInfo>,
    pub commons: HashMap<&'a [u8], u64>,
    /// The tables' symbols and the user data globals.
    pub syms: SymTable,
    pub data_globals: UserDataGlobalsLayout,
}

impl<'a> Layout<'a> {
    pub fn vaddr(&self, p: Placed) -> u64 {
        let base = match p.seg {
            Seg::Text => self.text_vaddr,
            Seg::Ro => self.ro_vaddr,
            Seg::Rw => self.rw_vaddr,
        };
        base + p.off
    }

    pub fn section_vaddr(&self, member: u32, ordinal: u32) -> Option<u64> {
        self.sections
            .get(&(member, ordinal))
            .map(|p| self.vaddr(*p))
    }

    pub fn got_slot_vaddr(&self, key: (SymKey<'a>, i64)) -> Option<u64> {
        self.got
            .get(&key)
            .map(|i| self.ro_vaddr + self.got_off + i * 8)
    }
}

/// Where a user function starts: a multiple of this. AArch64 takes an
/// Apple Silicon fetch line, x86-64 the 16 bytes compilers align a
/// function to.
pub fn fn_align(machine: ElfMachine) -> u64 {
    u64::from(super::machine::isa_ops(machine).fn_align)
}

fn align_up(v: u64, a: u64) -> u64 {
    v.next_multiple_of(a.max(1))
}

/// The largest alignment any live section of `kinds` asks for.
fn max_align(pool: &Pool<'_>, live: &Live<'_>, kinds: &[SectionKind]) -> u64 {
    live.sections
        .iter()
        .filter_map(|&(m, o)| pool.section(m, o))
        .filter(|s| kinds.contains(&s.kind))
        .map(|s| 1u64 << s.align_log2)
        .max()
        .unwrap_or(1)
}

/// Each live section of `kind`, in pull order, placed from `cur` in
/// `seg`; returns the new cursor.
fn place_kind<'a>(
    pool: &Pool<'a>,
    live: &Live<'a>,
    kind: SectionKind,
    seg: Seg,
    mut cur: u64,
    min_align: u64,
    into: &mut HashMap<(u32, u32), Placed>,
) -> u64 {
    for &(m, o) in &live.sections {
        let s = pool.section(m, o).expect("live sections exist");
        if s.kind != kind {
            continue;
        }
        cur = align_up(cur, (1u64 << s.align_log2).max(min_align));
        into.insert((m, o), Placed { seg, off: cur });
        cur += s.size;
    }
    cur
}

pub fn place<'a>(cfg: &LinkConfig<Elf64>, pool: &Pool<'a>, live: &Live<'a>) -> Layout<'a> {
    let has_tls =
        live.has_kind(pool, SectionKind::TlsData) || live.has_kind(pool, SectionKind::TlsBss);
    let mut sections = HashMap::new();
    let text = place_text(cfg, pool, live, has_tls, &mut sections);
    let ro = place_ro(cfg, pool, live, &text, &mut sections);
    let rw = place_rw(cfg, pool, live, has_tls, (&text, &ro), &mut sections);
    let mut syms = ro.tables.syms.clone();
    syms.merge(rw.syms);
    Layout {
        text_vaddr: text.vaddr,
        ro_vaddr: ro.vaddr,
        rw_vaddr: rw.vaddr,
        text_len: text.len,
        ro_len: ro.len,
        rw_file_len: rw.file_len,
        rw_memsz: rw.memsz,
        start_off: text.start_off,
        fn_vaddrs: text.fn_vaddrs,
        fn_offs: text.fn_offs,
        sections,
        tables: ro.tables,
        tables_off: ro.tables_off,
        got_off: ro.got_off,
        got: ro.got,
        ctors: ro.ctors,
        tcb_vaddr: rw.tcb_vaddr,
        auxv_vaddr: rw.auxv_vaddr,
        tls: rw.tls,
        commons: rw.commons,
        syms,
        data_globals: rw.data_globals,
    }
}

/// What `.text` holds, and where.
struct TextPart {
    vaddr: u64,
    /// Up to where `.rodata` follows it in the file.
    len: u64,
    start_off: u64,
    fn_offs: Vec<Option<u64>>,
    fn_vaddrs: Vec<u64>,
}

/// The headers, `_start`, the user functions, the members' text.
fn place_text(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'_>,
    live: &Live<'_>,
    has_tls: bool,
    sections: &mut HashMap<(u32, u32), Placed>,
) -> TextPart {
    let machine = cfg.format.machine;
    let fn_align = fn_align(machine);
    let phdrs = 4 + u64::from(has_tls);
    let headers = Elf64Ehdr::SIZE as u64 + phdrs * Elf64Phdr::SIZE as u64;
    let start_off = align_up(headers, fn_align);
    let mut cur = start_off + start_size(machine);
    let vaddr = Elf64::IMAGE_BASE;
    let mut fn_offs = Vec::with_capacity(cfg.funcs.len());
    let mut fn_vaddrs = Vec::with_capacity(cfg.funcs.len());
    for f in &cfg.funcs {
        if f.bytes.is_empty() {
            fn_offs.push(None);
            fn_vaddrs.push(0);
            continue;
        }
        cur = align_up(cur, fn_align);
        fn_offs.push(Some(cur));
        fn_vaddrs.push(vaddr + cur);
        cur += f.bytes.len() as u64;
    }
    let len = place_kind(pool, live, SectionKind::Text, Seg::Text, cur, 4, sections);
    // a segment's address is page-congruent with its file offset, so
    // the segment before it ends on the alignment its sections need
    let ro_align = max_align(pool, live, &[SectionKind::ReadOnly]).max(fn_align);
    TextPart {
        vaddr,
        len: align_up(len, ro_align),
        start_off,
        fn_offs,
        fn_vaddrs,
    }
}

fn tls_align(pool: &Pool<'_>, live: &Live<'_>) -> u64 {
    max_align(pool, live, &[SectionKind::TlsData, SectionKind::TlsBss])
}

/// `TORAJS_ELF_LINK_DIAG=1`: every placed section, user function and
/// link-defined symbol with its address, to stderr.
pub(super) fn dump(pool: &Pool<'_>, live: &Live<'_>, layout: &Layout<'_>) {
    for &(m, o) in &live.sections {
        let s = pool.section(m, o).expect("live sections exist");
        eprintln!(
            "{:#x} {:>8} {:?} {} {}",
            layout.section_vaddr(m, o).unwrap_or(0),
            s.size,
            s.kind,
            pool.member_name(m),
            String::from_utf8_lossy(s.name)
        );
    }
    for (name, v) in layout.syms.iter() {
        eprintln!("{v:#x} sym {name}");
    }
    for (i, v) in layout.fn_vaddrs.iter().enumerate() {
        if *v != 0 {
            eprintln!("{v:#x} fn #{i}");
        }
    }
    eprintln!(
        "text {:#x}+{:#x} ro {:#x}+{:#x} rw {:#x}+{:#x}/{:#x} tcb {:#x} tls {:?}",
        layout.text_vaddr,
        layout.text_len,
        layout.ro_vaddr,
        layout.ro_len,
        layout.rw_vaddr,
        layout.rw_file_len,
        layout.rw_memsz,
        layout.tcb_vaddr,
        layout.tls
    );
}

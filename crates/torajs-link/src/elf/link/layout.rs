//! Where everything lands: three segments at rising addresses, each
//! page-congruent with where its bytes follow the previous segment's
//! in the file, so no page of padding is written.
//!
//! - `.text` (RX): the headers, `_start`, the user functions on
//!   [`TEXT_FN_ALIGN`], then the members' text sections.
//! - `.rodata` (R): the members' read-only sections, the baked tables,
//!   the GOT, the constructor lists back to back in the order they run.
//! - `.data` (RW): the members' data sections; the thread control
//!   block with the main thread's thread-local block right after it,
//!   its initialised part in the file; then the zero-filled tail:
//!   thread-local bss, member bss, commons, the user data globals, the
//!   word `_start` keeps the auxiliary vector's address in.
//!
//! The main thread's thread-local block is laid out, not copied at
//! run time: its initialised bytes are the template's, written into
//! the file once, so `_start` only sets the thread pointer.

use std::collections::HashMap;

use super::pool::Pool;
use super::reach::{Live, SymKey};
use super::start::{AUXV_SYM, START_SIZE};
use super::tables::{Tables, lay_tables};
use crate::format::{Elf64, ObjectFormat};
use crate::isa_arm64::TEXT_FN_ALIGN;
use crate::link_config::LinkConfig;
use crate::member_record::SectionKind;
use crate::resolve::SymTable;
use crate::user_data_globals_layout::{
    apply_user_data_global_overrides, compute_user_data_globals_layout,
};
use torajs_elf::{Elf64Ehdr, Elf64Phdr};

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
    /// Distance from the thread pointer to the block: the 16-byte
    /// thread control block rounded up to the block's alignment
    /// (AAELF64 TLS variant I).
    pub tp_off: u64,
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
    pub tables: Tables,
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
    syms.extend(rw.syms);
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
    let phdrs = 4 + u64::from(has_tls);
    let headers = Elf64Ehdr::SIZE as u64 + phdrs * Elf64Phdr::SIZE as u64;
    let start_off = align_up(headers, u64::from(TEXT_FN_ALIGN));
    let mut cur = start_off + START_SIZE;
    let vaddr = Elf64::IMAGE_BASE;
    let mut fn_offs = Vec::with_capacity(cfg.funcs.len());
    let mut fn_vaddrs = Vec::with_capacity(cfg.funcs.len());
    for f in &cfg.funcs {
        if f.bytes.is_empty() {
            fn_offs.push(None);
            fn_vaddrs.push(0);
            continue;
        }
        cur = align_up(cur, u64::from(TEXT_FN_ALIGN));
        fn_offs.push(Some(cur));
        fn_vaddrs.push(vaddr + cur);
        cur += f.bytes.len() as u64;
    }
    let len = place_kind(pool, live, SectionKind::Text, Seg::Text, cur, 4, sections);
    // a segment's address is page-congruent with its file offset, so
    // the segment before it ends on the alignment its sections need
    let ro_align = max_align(pool, live, &[SectionKind::ReadOnly]).max(u64::from(TEXT_FN_ALIGN));
    TextPart {
        vaddr,
        len: align_up(len, ro_align),
        start_off,
        fn_offs,
        fn_vaddrs,
    }
}

/// What `.rodata` holds, and where.
struct RoPart<'a> {
    vaddr: u64,
    len: u64,
    tables: Tables,
    tables_off: u64,
    got_off: u64,
    got: HashMap<(SymKey<'a>, i64), u64>,
    ctors: (u64, u64),
}

/// The members' read-only sections, the tables, the GOT, the
/// constructor lists.
fn place_ro<'a>(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'a>,
    live: &Live<'a>,
    text: &TextPart,
    sections: &mut HashMap<(u32, u32), Placed>,
) -> RoPart<'a> {
    let page = Elf64::PAGE;
    let vaddr = align_up(text.vaddr + text.len, page) + text.len % page;
    let cur = place_kind(pool, live, SectionKind::ReadOnly, Seg::Ro, 0, 1, sections);
    let tables_off = align_up(cur, 16);
    let tables = lay_tables(cfg, tables_off as u32, vaddr + tables_off);
    let got_off = align_up(tables_off + u64::from(tables.total), 8);
    let got: HashMap<_, _> = (live.got.iter().enumerate())
        .map(|(i, k)| (*k, i as u64))
        .collect();
    let ctors_off = align_up(got_off + 8 * got.len() as u64, 8);
    let mut cur = ctors_off;
    // back to back, no padding between: `_start` calls every word
    for (m, o) in constructor_order(pool, live) {
        let s = pool.section(m, o).expect("live sections exist");
        sections.insert(
            (m, o),
            Placed {
                seg: Seg::Ro,
                off: cur,
            },
        );
        cur += s.size;
    }
    let rw_align = max_align(pool, live, &[SectionKind::Data, SectionKind::Bss])
        .max(tls_align(pool, live))
        .max(u64::from(TEXT_FN_ALIGN));
    RoPart {
        vaddr,
        len: align_up(cur, rw_align),
        tables,
        tables_off,
        got_off,
        got,
        ctors: (vaddr + ctors_off, vaddr + cur),
    }
}

fn tls_align(pool: &Pool<'_>, live: &Live<'_>) -> u64 {
    max_align(pool, live, &[SectionKind::TlsData, SectionKind::TlsBss])
}

/// What `.data` holds, and where.
struct RwPart<'a> {
    vaddr: u64,
    file_len: u64,
    memsz: u64,
    tcb_vaddr: u64,
    auxv_vaddr: u64,
    tls: Option<TlsInfo>,
    commons: HashMap<&'a [u8], u64>,
    /// The user data globals and the auxiliary vector word.
    syms: SymTable,
}

/// The members' data, the thread control block and the main thread's
/// thread-local block, then the zero-filled tail.
fn place_rw<'a>(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'a>,
    live: &Live<'a>,
    has_tls: bool,
    (text, ro): (&TextPart, &RoPart<'a>),
    sections: &mut HashMap<(u32, u32), Placed>,
) -> RwPart<'a> {
    let page = Elf64::PAGE;
    let vaddr = align_up(ro.vaddr + ro.len, page) + (text.len + ro.len) % page;
    let tls_align = tls_align(pool, live);
    let cur = place_kind(pool, live, SectionKind::Data, Seg::Rw, 0, 1, sections);
    let tp_off = align_up(16, tls_align);
    let tcb_off = align_up(cur, tls_align.max(16));
    let tmpl_off = tcb_off + tp_off;
    let file_len = place_kind(
        pool,
        live,
        SectionKind::TlsData,
        Seg::Rw,
        tmpl_off,
        1,
        sections,
    );
    let cur = place_kind(
        pool,
        live,
        SectionKind::TlsBss,
        Seg::Rw,
        file_len,
        1,
        sections,
    );
    let tls = has_tls.then_some(TlsInfo {
        tmpl_vaddr: vaddr + tmpl_off,
        filesz: file_len - tmpl_off,
        memsz: cur - tmpl_off,
        align: tls_align,
        tp_off,
    });
    let mut cur = place_kind(pool, live, SectionKind::Bss, Seg::Rw, cur, 1, sections);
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
    syms.insert(AUXV_SYM.into(), auxv_vaddr);
    RwPart {
        vaddr,
        file_len,
        memsz: (auxv_vaddr - vaddr + 8).max(file_len),
        tcb_vaddr: vaddr + tcb_off,
        auxv_vaddr,
        tls,
        commons,
        syms,
    }
}

/// The live constructor lists in the order they run: every
/// `.preinit_array`, then the `.init_array.<N>` lists by rising `N`
/// and the unnumbered ones as `N` = 65536, ld's
/// `SORT_BY_INIT_PRIORITY`; pull order within each.
fn constructor_order(pool: &Pool<'_>, live: &Live<'_>) -> Vec<(u32, u32)> {
    let mut lists: Vec<((u8, u32), (u32, u32))> = live
        .sections
        .iter()
        .filter_map(|&(m, o)| {
            let s = pool.section(m, o)?;
            let rank = match s.kind {
                SectionKind::PreinitArray => (0, 0),
                SectionKind::InitArray => (1, init_priority(s.name)),
                _ => return None,
            };
            Some((rank, (m, o)))
        })
        .collect();
    lists.sort_by_key(|&(rank, _)| rank);
    lists.into_iter().map(|(_, at)| at).collect()
}

/// The priority an `.init_array.<N>` name carries, 65536 for any other.
fn init_priority(name: &[u8]) -> u32 {
    name.strip_prefix(b".init_array.")
        .and_then(|n| std::str::from_utf8(n).ok()?.parse().ok())
        .unwrap_or(65536)
}

#[cfg(test)]
mod tests {
    use super::init_priority;

    #[test]
    fn numbered_lists_run_first_by_number() {
        assert_eq!(init_priority(b".init_array.90"), 90);
        assert_eq!(init_priority(b".init_array.00099"), 99);
        assert_eq!(init_priority(b".init_array"), 65536);
        assert!(init_priority(b".init_array.90") < init_priority(b".init_array"));
    }
}

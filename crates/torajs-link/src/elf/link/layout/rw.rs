//! `.data`: the members' data sections, the thread control block with
//! the main thread's thread-local block, then the zero-filled tail.

use std::collections::HashMap;

use super::ro::RoPart;
use super::{Placed, Seg, TextPart, TlsInfo, align_up, place_kind, tls_align};
use crate::elf::link::pool::Pool;
use crate::elf::link::reach::Live;
use crate::elf::link::start::AUXV_SYM;
use crate::format::{Elf64, ObjectFormat};
use crate::link_config::LinkConfig;
use crate::member_record::SectionKind;
use crate::resolve::SymTable;
use crate::user_data_globals_layout::{
    apply_user_data_global_overrides, compute_user_data_globals_layout,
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

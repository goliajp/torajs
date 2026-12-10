//! The rows of the artifact's static symbol table, written only when
//! the build keeps the runtime's symbols (`tr build --no-strip`), as
//! the Mach-O link keeps them in its `LC_SYMTAB` then: `_start`, the
//! user functions, the link's own tables, and every function, object
//! and thread-local the live member sections define. A global name
//! has one row, the definition the link resolved it to. A stripped
//! build carries no table, so the default artifact pays nothing for it.

use std::collections::HashSet;

use torajs_elf::{STB_LOCAL, STT_FUNC, STT_OBJECT, STT_TLS};

use super::ElfLinkError;
use super::layout::Layout;
use super::pool::{Pool, SymRef};
use super::reach::Live;
use super::start::start_size;
use crate::elf::read::member_obj::SymSection;
use crate::elf::write::symtab::ElfSym;
use crate::format::Elf64;
use crate::link_config::LinkConfig;
use crate::symbol::{LinkerOwn, RowName};

pub fn rows(
    cfg: &LinkConfig<Elf64>,
    pool: &Pool<'_>,
    live: &Live<'_>,
    layout: &Layout<'_>,
) -> Result<Vec<ElfSym>, ElfLinkError> {
    let sym = |name: &[u8], vaddr, size, kind, global| ElfSym {
        name: name.to_vec(),
        vaddr,
        size,
        kind,
        global,
    };
    let start = layout.text_vaddr + layout.start_off;
    let mut out = vec![sym(
        RowName::Linker(LinkerOwn::ElfStart).spelled().as_bytes(),
        start,
        start_size(cfg.format.machine),
        STT_FUNC,
        true,
    )];
    for (f, &v) in cfg.funcs.iter().zip(&layout.fn_vaddrs) {
        if !f.bytes.is_empty() {
            let size = f.bytes.len() as u64;
            out.push(sym(
                RowName::Ours(f.name.symbol()).spelled().as_bytes(),
                v,
                size,
                STT_FUNC,
                f.exported,
            ));
        }
    }
    for (name, &v) in layout.syms.iter() {
        out.push(sym(
            RowName::Ours(name).spelled().as_bytes(),
            v,
            0,
            STT_OBJECT,
            true,
        ));
    }
    // by name: the map's order differs from run to run
    let mut commons: Vec<(&[u8], u64)> = layout.commons.iter().map(|(n, v)| (*n, *v)).collect();
    commons.sort_unstable();
    for (name, v) in commons {
        out.push(sym(name, v, 0, STT_OBJECT, true));
    }
    // a global user definition wins over a member's; a local one (a
    // user fn the program does not export) leaves the name to the member
    let taken: HashSet<Vec<u8>> = out
        .iter()
        .filter(|s| s.global)
        .map(|s| s.name.clone())
        .collect();
    let mut members: Vec<u32> = live.sections.iter().map(|&(m, _)| m).collect();
    members.sort_unstable();
    members.dedup();
    for m in members {
        let obj = &pool.members[m as usize].obj;
        let symbols = obj.symbols().map_err(|e| pool.member_error(m, e))?;
        for (i, s) in symbols.iter().enumerate() {
            let SymSection::Index(ordinal) = s.section else {
                continue;
            };
            let kind = s.sym.kind();
            if s.name.is_empty() || ![STT_FUNC, STT_OBJECT, STT_TLS].contains(&kind) {
                continue;
            }
            let Some(at) = layout.section_vaddr(m, ordinal) else {
                continue;
            };
            let global = s.sym.bind() != STB_LOCAL;
            let row = SymRef {
                member: m,
                row: i as u32 + 1,
            };
            if global && (taken.contains(s.name) || pool.find(s.name) != Some(row)) {
                continue;
            }
            out.push(sym(s.name, at + s.sym.value, s.sym.size, kind, global));
        }
    }
    Ok(out)
}

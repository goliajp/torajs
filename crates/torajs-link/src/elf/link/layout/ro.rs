//! `.rodata`: the members' read-only sections, the baked tables, the
//! GOT, then the constructor lists back to back in the order they run.

use std::collections::HashMap;

use super::{Placed, Seg, TextPart, align_up, max_align, place_kind, tls_align};
use crate::elf::link::pool::Pool;
use crate::elf::link::reach::{Live, SymKey};
use crate::format::{Elf64, ObjectFormat};
use crate::isa_arm64::TEXT_FN_ALIGN;
use crate::link_config::LinkConfig;
use crate::member_record::SectionKind;
use crate::program_tables::{ProgramTables, lay_program_tables};

/// What `.rodata` holds, and where.
pub(super) struct RoPart<'a> {
    pub(super) vaddr: u64,
    pub(super) len: u64,
    pub(super) tables: ProgramTables,
    pub(super) tables_off: u64,
    pub(super) got_off: u64,
    pub(super) got: HashMap<(SymKey<'a>, i64), u64>,
    pub(super) ctors: (u64, u64),
}

/// The members' read-only sections, the tables, the GOT, the
/// constructor lists.
pub(super) fn place_ro<'a>(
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
    let tables = lay_program_tables(cfg, tables_off as u32, vaddr + tables_off);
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

/// The live constructor lists in the order they run: every
/// `.preinit_array`, then the `.init_array.<N>` lists by rising `N`
/// and the unnumbered ones as `N` = 65536, ld's
/// `SORT_BY_INIT_PRIORITY`; within one priority in input order,
/// member by member and each member's by section index, as ld takes
/// them, whatever order the reach pulled them in.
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
    lists.sort_unstable();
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

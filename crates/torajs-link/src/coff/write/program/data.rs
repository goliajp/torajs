//! `.rdata` (the string literals and the pointer tables) and `.bss`
//! (the data globals).

use torajs_pe::IMAGE_REL_AMD64_ADDR64;

use super::{RDATA_AT, Reloc, Sec, TEXT_AT, To};
use crate::format::ObjectFormat;
use crate::link_config::LinkConfig;
use crate::link_defs::{self, PlacedDef};
use crate::program_tables::{ProgramTables, lay_pointer_tables, program_table_bytes};
use crate::resolve::SymTable;
use crate::user_data_globals_layout::compute_user_data_globals_layout;
use crate::user_strings_emit::apply_user_string_overrides;
use crate::user_strings_layout::compute_user_strings_layout;
use crate::user_vtables_layout::UserVtablesLayout;

pub(super) struct Data {
    pub(super) rdata: Vec<u8>,
    /// One `ADDR64` per pointer slot with a target.
    pub(super) relocs: Vec<Reloc>,
    /// `.bss`'s size and alignment, `None` without data globals.
    pub(super) bss: Option<(u32, u32)>,
    /// The tables' names and offsets in `.rdata`.
    tables: SymTable,
    pub(super) definitions: Vec<(Sec, PlacedDef<'static>)>,
    /// The data globals' names and offsets in `.bss`.
    globals: Vec<(String, u32)>,
}

/// `.rdata` and `.bss` of `cfg`, the functions at `fn_vaddrs` in the
/// layouts' terms.
pub(super) fn lay<F: ObjectFormat>(
    cfg: &LinkConfig<F>,
    fn_vaddrs: &[u64],
    collect_defs: bool,
) -> Data {
    let t = lay_tables(cfg);
    let slots = t.pointer_slots(fn_vaddrs, 0);
    let targets = slots
        .each_ref()
        .map(|s| -> Vec<Option<(Sec, u32)>> { s.iter().map(|&(_, to)| target(to)).collect() });
    let fields = targets.each_ref().map(|s| -> Vec<u64> {
        s.iter()
            .map(|t| t.map_or(0, |(_, off)| u64::from(off)))
            .collect()
    });
    let rdata = program_table_bytes(cfg, &t, fn_vaddrs, fields.each_ref().map(Vec::as_slice));
    let relocs = (slots.iter().flatten().zip(targets.iter().flatten()))
        .filter_map(|(&(at, _), to)| {
            let (sec, _) = (*to)?;
            Some(Reloc {
                at: u32::try_from(at).expect("a slot within 4 GiB"),
                kind: IMAGE_REL_AMD64_ADDR64,
                to: To::Sec(sec),
            })
        })
        .collect();
    let g = compute_user_data_globals_layout(&cfg.data_globals, 0);
    let mut definitions = Vec::new();
    if collect_defs {
        definitions.extend(
            link_defs::strings(&t.strings)
                .chain(link_defs::pointers::<F>(&t.pointers))
                .map(|def| (Sec::Rdata, def.into_owned())),
        );
        definitions.extend(link_defs::data(&g).map(|def| (Sec::Bss, def.into_owned())));
    }
    let tables = t.syms.subtract_base(RDATA_AT);
    let bss = (!cfg.data_globals.is_empty()).then(|| (g.total_vmsize, 1 << g.align_log2));
    let globals = (g.entries.into_iter())
        .map(|e| (e.sym.to_string(), e.section_offset))
        .collect();
    Data {
        rdata,
        relocs,
        bss,
        tables,
        definitions,
        globals,
    }
}

/// The strings, then the pointer tables, from `.rdata`'s first byte:
/// [`crate::program_tables::lay_program_tables`] without the relative
/// tables, which live in `.text`.
fn lay_tables<F: ObjectFormat>(cfg: &LinkConfig<F>) -> ProgramTables {
    let strings = compute_user_strings_layout(&cfg.strings, 0, RDATA_AT);
    let at = strings.total_size;
    let vaddr = RDATA_AT + u64::from(at);
    let pointers = lay_pointer_tables(cfg, at, vaddr);
    let mut syms = SymTable::new();
    apply_user_string_overrides(&strings, &mut syms);
    pointers.apply_overrides::<F>(&mut syms);
    let total = at + pointers.total;
    ProgramTables {
        strings,
        vtables: UserVtablesLayout {
            file_offset: at,
            vaddr,
            ..UserVtablesLayout::default()
        },
        pointers,
        vaddr: RDATA_AT,
        total,
        syms,
    }
}

/// The section and offset of a pointer slot's target `to`, an address
/// in the layouts' terms; `None` for a null slot.
fn target(to: u64) -> Option<(Sec, u32)> {
    let (sec, base) = match to {
        0 => return None,
        TEXT_AT..RDATA_AT => (Sec::Text, TEXT_AT),
        RDATA_AT.. => (Sec::Rdata, RDATA_AT),
        _ => panic!("a pointer slot's target {to:#x} lies in no section"),
    };
    Some((
        sec,
        u32::try_from(to - base).expect("a section under 4 GiB"),
    ))
}

impl Data {
    /// The tables' names, then the data globals', with their offsets.
    pub(super) fn syms(&self) -> impl Iterator<Item = (&str, Sec, u32)> {
        let tables = (self.tables.iter()).map(|(n, &off)| (n.spelled(), Sec::Rdata, off as u32));
        let globals = (self.globals.iter()).map(|(n, off)| (n.as_str(), Sec::Bss, *off));
        tables.chain(globals)
    }

    /// The tables the runtime reads by name.
    pub(super) fn faces(&self) -> impl Iterator<Item = (&crate::symbol::Symbol, Sec, u32, bool)> {
        self.tables
            .definitions()
            .filter(|(_, _, source)| *source == crate::resolve::By::StandIn)
            .map(|(n, off, _)| (n, Sec::Rdata, off as u32, false))
    }
}

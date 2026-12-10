//! Definition records for the optional link map, before names are folded into a symbol index.

use std::borrow::Cow;
use std::fmt::Write;

use crate::format::ObjectFormat;
use crate::link_config::LinkConfig;
use crate::program_tables::PointerTables;
use crate::symbol::StandIn;
use crate::user_data_globals_layout::UserDataGlobalsLayout;
use crate::user_regex_baked_layout::OUTER_META_SIZE;
use crate::user_strings_layout::{STR_HEADER_SIZE, UserStringsLayout};
use crate::user_vtables_layout::UserVtablesLayout;

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Function,
    Data,
    Table,
    String,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Self::Function => "fn",
            Self::Data => "data",
            Self::Table => "table",
            Self::String => "string",
        }
    }
}

pub(crate) struct PlacedDef<'a> {
    pub kind: Kind,
    pub name: Cow<'a, str>,
    pub vaddr: u64,
    pub size: u64,
}

impl<'a> PlacedDef<'a> {
    pub(crate) fn new(kind: Kind, name: impl Into<Cow<'a, str>>, vaddr: u64, size: u64) -> Self {
        Self {
            kind,
            name: name.into(),
            vaddr,
            size,
        }
    }

    pub(crate) fn into_owned(self) -> PlacedDef<'static> {
        PlacedDef::new(self.kind, self.name.into_owned(), self.vaddr, self.size)
    }
}

pub(crate) fn functions<'a, F>(
    cfg: &'a LinkConfig<F>,
    addresses: &'a [u64],
) -> impl Iterator<Item = PlacedDef<'a>> {
    cfg.funcs
        .iter()
        .zip(addresses)
        .filter(|(f, _)| !f.bytes.is_empty())
        .map(|(f, &vaddr)| {
            PlacedDef::new(
                Kind::Function,
                f.name.spelled(),
                vaddr,
                f.bytes.len() as u64,
            )
        })
}

pub(crate) fn data(layout: &UserDataGlobalsLayout) -> impl Iterator<Item = PlacedDef<'_>> {
    layout.entries.iter().map(|entry| {
        PlacedDef::new(
            Kind::Data,
            entry.sym.spelled(),
            entry.vaddr,
            u64::from(entry.size),
        )
    })
}

pub(crate) fn strings(layout: &UserStringsLayout) -> impl Iterator<Item = PlacedDef<'_>> {
    layout.entries.iter().flat_map(|entry| {
        let storage = PlacedDef::new(
            Kind::String,
            entry.sym.spelled(),
            entry.vaddr,
            u64::from(entry.payload_size),
        );
        let alias = entry
            .payload_alias
            .as_ref()
            .map(|symbol| symbol.spelled())
            .map(|name| {
                PlacedDef::new(
                    Kind::String,
                    name,
                    entry.vaddr + u64::from(STR_HEADER_SIZE),
                    0,
                )
            });
        std::iter::once(storage).chain(alias)
    })
}

pub(crate) fn vtables(layout: &UserVtablesLayout) -> impl Iterator<Item = PlacedDef<'_>> {
    layout.entries.iter().map(|entry| {
        PlacedDef::new(
            Kind::Table,
            entry.sym.spelled(),
            entry.vaddr,
            u64::from(entry.byte_size),
        )
    })
}

pub(crate) fn pointers<F: ObjectFormat>(
    layout: &PointerTables,
) -> impl Iterator<Item = PlacedDef<'_>> {
    let class_layouts = &layout.class_layouts;
    let fn_names = &layout.fn_names;
    let class_names = &layout.class_names;
    let tables = [
        (
            class_layouts.total_size,
            [
                (
                    StandIn::__torajs_class_layouts,
                    class_layouts.outer_vaddr,
                    class_layouts.count_vaddr - class_layouts.outer_vaddr,
                ),
                (
                    StandIn::__torajs_n_class_layouts,
                    class_layouts.count_vaddr,
                    4,
                ),
            ],
        ),
        (
            fn_names.total_size,
            [
                (
                    StandIn::__torajs_fn_name_table,
                    fn_names.table_vaddr,
                    fn_names.entries.len() as u64
                        * u64::from(crate::fn_name_table_layout::ENTRY_SIZE),
                ),
                (
                    StandIn::__torajs_fn_name_table_count,
                    fn_names.count_vaddr,
                    u64::from(crate::fn_name_table_layout::COUNT_SIZE),
                ),
            ],
        ),
        (
            class_names.total_size,
            [
                (
                    StandIn::__torajs_class_name_table,
                    class_names.table_vaddr,
                    class_names.entries.len() as u64
                        * u64::from(crate::class_name_table_layout::ENTRY_SIZE),
                ),
                (
                    StandIn::__torajs_n_class_names,
                    class_names.count_vaddr,
                    u64::from(crate::class_name_table_layout::COUNT_SIZE),
                ),
            ],
        ),
    ];
    tables
        .into_iter()
        .filter(|(total, _)| *total != 0)
        .flat_map(|(_, definitions)| definitions)
        .map(|(name, address, size)| {
            let name = crate::symbol::c_symbol_static::<F>(name.into()).into_spelled();
            PlacedDef::new(Kind::Table, name, address, size)
        })
        .chain(layout.regex.entries.iter().map(|entry| {
            PlacedDef::new(
                Kind::Table,
                entry.meta_sym.spelled(),
                entry.meta_vaddr,
                u64::from(OUTER_META_SIZE),
            )
        }))
}

#[cold]
#[inline(never)]
pub(crate) fn print<'a, F>(cfg: &LinkConfig<F>, placed: impl Iterator<Item = PlacedDef<'a>>) {
    let mut out = String::new();
    let table_count = cfg.vtable_globals.len()
        + cfg.baked_regex_entries.len()
        + 2 * usize::from(!cfg.class_layouts.is_empty() || cfg.force_emit_class_layouts_globals)
        + 2 * usize::from(!cfg.fn_name_globals.is_empty() || cfg.force_emit_fn_name_globals)
        + 2 * usize::from(!cfg.class_names.is_empty() || cfg.force_emit_class_names_globals);
    let _ = writeln!(
        out,
        "[linkmap] defs fn={} data={} table={} string={}",
        cfg.funcs.iter().filter(|f| !f.bytes.is_empty()).count(),
        cfg.data_globals.len(),
        table_count,
        cfg.strings.len()
            + cfg
                .strings
                .iter()
                .filter(|s| s.payload_alias.is_some())
                .count(),
    );
    for def in placed {
        let _ = writeln!(
            out,
            "[linkmap] sym {} {:#x} {} {}",
            def.kind.label(),
            def.vaddr,
            def.size,
            def.name,
        );
    }
    eprint!("{out}");
}

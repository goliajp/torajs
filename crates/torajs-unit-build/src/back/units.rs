//! Linking precompiled units into a program (`Module::linked_units`,
//! in link order): the units' machine code takes the place of the
//! program's declarations of their functions.
//!
//! A program that links a unit declares each function of it the
//! program calls or takes the address of, by the name the unit's row
//! carries. The unit's function of that name fills the declaration's
//! slot, so every call and address the program's code holds reaches it
//! unchanged, and the tables that list functions by slot (vtables,
//! method rows, function names) need nothing new. A function the
//! program does not declare and a placed function's code reaches is
//! appended after the program's own; one nothing reaches is left out.
//! When several units have a function of one name, [`reach`] says which
//! of them the name means.
//!
//! A unit's relocations are rewritten into the program's terms: a
//! function of the unit by its slot, a string of the unit by the
//! program's string of the same bytes (or a new one), a data global
//! by its unit's place in link order and its row, a vtable by its
//! name, a runtime name as the object format spells it.
//! [`mod@by_name`] says where a function the unit names lands.
//! The unit's function name rows join the program's.
//!
//! Before any code is placed, the link checks that each unit is the one
//! the program was compiled against ([`check`]): the same target, a
//! signature row for every slot it fills whose types match each call
//! the program makes of it, and the unit's class layouts at the tags
//! the program gave them. A mismatch stops the build.

use std::collections::HashSet;

use torajs_codegen::reloc::AsmReloc;
use torajs_core::ssa::{FuncId, Module, StringLiteral};
use torajs_link::link_config::{LinkFn, UserDataGlobalEntry, UserFnNameEntry, UserStringEntry};
use torajs_link::symbol::{ProgramName, SsaName, program_symbol};
use torajs_unit as fmt;
use torajs_unit::{
    DataRow, FnNameRow, FunctionRow, RelocRow, RelocTargetRef, ScanFactRow, StringRow, UnitView,
};

use crate::class_cells::CELLS_ESCAPE;
use crate::link_facts::FnFacts;

mod by_name;
mod check;
mod convert;
mod reach;
mod report;
mod strings;
#[cfg(test)]
mod tests;

use by_name::{PlaceError, by_name};
use convert::{At, facts, frame, reloc};
use reach::{declared, owners, reached};
pub(super) use report::report_placement;
use strings::Strings;

/// Who defines a function slot in the program being linked.
pub(super) enum Slot<'m> {
    Body(Vec<AsmReloc>),
    Unit,
    External { c_name: &'m str },
}

/// What placing the units adds to the program's tables besides functions.
#[derive(Default)]
pub struct Placed {
    pub strings: Vec<UserStringEntry>,
    pub data_globals: Vec<UserDataGlobalEntry>,
    pub fn_names: Vec<UserFnNameEntry>,
    /// What the link's judgments read off each placed function that
    /// the program's SSA does not hold.
    pub facts: Vec<PlacedFacts>,
}

/// The judgment facts of one placed function of a unit.
pub struct PlacedFacts {
    pub slot: usize,
    pub symbol: String,
    pub facts: FnFacts,
}

/// Place the units `module` links, if any, into `funcs` (indexed by
/// `FuncId`, the program's functions compiled), adding each placed
/// function's loops to `looped`. The build stops on a unit that does
/// not check out against the program.
pub(super) fn place<F: torajs_link::format::ObjectFormat>(
    module: &Module,
    isa: torajs_target::Isa,
    funcs: &mut Vec<LinkFn>,
    kinds: &mut Vec<Slot<'_>>,
    looped: &mut Vec<(usize, Vec<(u32, u32)>)>,
) -> Result<Placed, PlaceError> {
    if module.linked_units.is_empty() {
        return Ok(Placed::default());
    }
    let views: Vec<_> = module.linked_units.iter().map(|b| linked_view(b)).collect();
    let runtime_names: HashSet<_> = module
        .funcs
        .iter()
        .filter(|f| f.origin.is_kernel() && f.is_declaration())
        .map(|f| f.name.as_str())
        .collect();
    for view in &views {
        assert!(
            view.rows::<FunctionRow>()
                .all(|row| !runtime_names.contains(row.symbol)),
            "a linked unit defines a runtime declaration"
        );
    }
    let owners = owners(&views);
    let declared = declared(module);
    let on = reached(&views, &declared, &owners);
    let slots = reach::slots(&views, &declared, &owners, &on, funcs);
    for (view, slots) in views.iter().zip(&slots) {
        if let Err(e) = check::unit::<F>(view, module, isa, slots) {
            stop(&e);
        }
    }
    let by_name = by_name(module, &owners, &slots);
    kinds.resize_with(funcs.len(), || Slot::Unit);
    let mut placed = Placed::default();
    let mut strings = Strings::of(module);
    let mut refs = (0, 0);
    for (k, (view, slots)) in views.iter().zip(&slots).enumerate() {
        let at = At {
            view,
            unit: k as u32,
            slots,
            by_name: &by_name,
        };
        place_code::<F>(&at, &mut strings, funcs, kinds, looped, &mut refs)?;
        place_tables(&at, &mut strings, &mut placed);
    }
    placed.strings = strings.added;
    if std::env::var_os("TORAJS_UNIT_STUB_DIAG").is_some() {
        let (runtime, program) = refs;
        let units = views.len();
        eprintln!("unit-targets units={units} runtime={runtime} program={program}");
    }
    Ok(placed)
}

/// The code of one unit's placed functions, into their slots. `refs`
/// counts their references to the runtime and to the program.
fn place_code<F: torajs_link::format::ObjectFormat>(
    at: &At,
    strings: &mut Strings,
    funcs: &mut [LinkFn],
    kinds: &mut [Slot<'_>],
    looped: &mut Vec<(usize, Vec<(u32, u32)>)>,
    refs: &mut (u32, u32),
) -> Result<(), PlaceError> {
    for (u, slot) in at.slots.iter().enumerate() {
        let Some(slot) = *slot else { continue };
        let row = at.view.row::<FunctionRow>(u);
        let relocs = (at.view.rows_in::<RelocRow>(row.relocs))
            .inspect(|r| match r.target {
                RelocTargetRef::Runtime(_) => refs.0 += 1,
                RelocTargetRef::Program(_) => refs.1 += 1,
                _ => {}
            })
            .map(|r| reloc::<F>(at, strings, r))
            .collect::<Result<_, _>>()?;
        let f = &mut funcs[slot];
        kinds[slot] = Slot::Unit;
        f.name = program_symbol(ProgramName::Fn {
            name: SsaName::unit_function(row),
            local: false,
        });
        f.bytes = row.code.to_vec();
        f.relocs = relocs;
        f.frame = frame(&row.frame);
        let loops: Vec<(u32, u32)> = (at.view.rows_in::<fmt::Loop>(row.loops))
            .map(|l| (l.start, l.end))
            .collect();
        if !loops.is_empty() {
            looped.push((slot, loops));
        }
    }
    Ok(())
}

/// One unit's data globals, function names and judgment facts.
fn place_tables(at: &At, strings: &mut Strings, placed: &mut Placed) {
    for (row, d) in at.view.rows::<DataRow>().enumerate() {
        if !d.init.is_empty() {
            stop(&format!("data global `{}` has initial bytes", d.name));
        }
        placed.data_globals.push(UserDataGlobalEntry {
            sym: program_symbol(convert::unit_data(at.unit, row as u32)),
            size: d.size,
            align_log2: d.align.trailing_zeros() as u8,
        });
    }
    if at.view.count(fmt::Section::DataRelocs) != 0 {
        stop("a data global holds an address");
    }
    for n in at.view.rows::<FnNameRow>() {
        let Some(slot) = at.slots[n.func as usize] else {
            continue;
        };
        let name = strings.intern(&StringLiteral::encode_from_str(n.name));
        let source = n.source.map(|s| {
            let row = at.view.row::<StringRow>(s as usize);
            (strings.unit(at.view, s), row.length)
        });
        placed.fn_names.push(UserFnNameEntry {
            func_id: FuncId(slot as u32),
            name_ptr_sym: program_symbol(ProgramName::StrLit(name as u32)).into_symbol(),
            name_len: n.name.chars().count() as u32,
            arity: n.arity,
            src_ptr_sym: source
                .map(|(s, _)| program_symbol(ProgramName::StrLit(s as u32)).into_symbol()),
            src_len: source.map_or(0, |(_, len)| len),
        });
    }
    placed.facts.extend(facts(at.view, at.slots));
}

/// Whether the class cells stay in their inits in every function the
/// program places of each unit `module` links (the unit's
/// [`CELLS_ESCAPE`] fact); true without a unit.
pub fn unit_cells_private(module: &Module) -> bool {
    if module.linked_units.is_empty() {
        return true;
    }
    let views: Vec<_> = module.linked_units.iter().map(|b| linked_view(b)).collect();
    let placed = reached(&views, &declared(module), &owners(&views));
    views.iter().zip(&placed).all(|(view, placed)| {
        let Some(fact) = view.rows::<ScanFactRow>().find(|f| f.name == CELLS_ESCAPE) else {
            stop("it records no class cell judgment");
        };
        (fact.data.as_chunks::<4>().0.iter())
            .map(|&w| u32::from_le_bytes(w) as usize)
            .all(|u| !placed.get(u).copied().unwrap_or(true))
    })
}

/// A unit the program links: the front end read it as a unit when
/// it took the unit's tags, so its rows are not checked again.
fn linked_view(bytes: &[u8]) -> UnitView<'_> {
    UnitView::accepted(bytes).unwrap_or_else(|e| stop(&format!("{e}")))
}

fn stop(why: &str) -> ! {
    eprintln!("error: the linked unit does not fit the program: {why}");
    std::process::exit(1);
}

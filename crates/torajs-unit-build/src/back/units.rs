//! Linking a precompiled unit into a program (`Module::linked_unit`):
//! the unit's machine code takes the place of the program's
//! declarations of its functions.
//!
//! A program that links the unit declares each function of it the
//! program calls or takes the address of, by the name the unit's row
//! carries. The unit's function of that name fills the declaration's
//! slot, so every call and address the program's code holds reaches it
//! unchanged, and the tables that list functions by slot (vtables,
//! method rows, function names) need nothing new. A function of the
//! unit the program does not declare and the unit's code reaches is
//! appended after the program's own; one nothing reaches is left out.
//!
//! The unit's relocations are rewritten into the program's terms: a
//! function of the unit by its slot, a string of the unit by the
//! program's string of the same bytes (or a new one), a data global
//! by its name, any other symbol by the name the unit wrote, which the
//! unit spells as the program's link does. The unit's function name
//! rows join the program's.
//!
//! Before any of it, the link checks that the unit is the one the
//! program was compiled against ([`check`]): the same target, a
//! signature row for every slot it fills whose types match each call
//! the program makes of it, and the unit's class layouts at the tags
//! the program gave them. A mismatch stops the build.

use std::collections::{HashMap, HashSet};

use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reloc::{AsmCallTarget, AsmReloc, AsmRelocKind, CodeRef};
use torajs_core::ssa::{FuncId, GlobalTarget, Module, StringLiteral};
use torajs_link::link_config::{LinkFn, UserDataGlobalEntry, UserFnNameEntry, UserStringEntry};
use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};
use torajs_link::symbol::{ProgramName, SsaName, program_symbol, unit_program_reference};
use torajs_unit as fmt;
use torajs_unit::{
    DataRow, FnNameRow, FunctionRow, RelocRow, RelocTargetRef, ScanFactRow, StringRow, UnitView,
};

use crate::class_cells::CELLS_ESCAPE;
use crate::link_facts::{self, FnFacts};

mod check;
mod strings;
#[cfg(test)]
mod tests;

use strings::Strings;

/// Who defines a function slot in the program being linked.
pub(super) enum Slot<'m> {
    Body(Vec<AsmReloc>),
    Unit,
    External { c_name: &'m str },
}

/// Print the placement counts; the caller checks that a unit is linked
/// and `TORAJS_UNIT_STUB_DIAG` is set.
pub(super) fn report_placement(module: &Module, kinds: &[Slot<'_>]) {
    let from_unit = |id: FuncId| matches!(kinds.get(id.0 as usize), Some(Slot::Unit));
    let (declared, appended) = kinds.split_at(module.funcs.len());
    let count = |slots: &[Slot<'_>]| {
        slots
            .iter()
            .filter(|slot| matches!(slot, Slot::Unit))
            .count()
    };
    let mut calls = 0;
    let mut addrs = 0;
    let mut boxed = 0;
    for reloc in kinds
        .iter()
        .filter_map(|slot| match slot {
            Slot::Body(relocs) => Some(relocs.as_slice()),
            _ => None,
        })
        .flatten()
    {
        let address = match &reloc.kind {
            AsmRelocKind::CallSite {
                target: AsmCallTarget::Func(id),
            } => {
                let callee = module
                    .vd_binds
                    .iter()
                    .find_map(|(decl, body)| (*id == *decl).then_some(*body))
                    .unwrap_or(*id);
                calls += usize::from(from_unit(callee));
                continue;
            }
            AsmRelocKind::CallSite { .. } => continue,
            AsmRelocKind::Page21 { target_sym }
            | AsmRelocKind::PageOff12 { target_sym }
            | AsmRelocKind::Pc32 { target_sym }
            | AsmRelocKind::AbsPtr64 { target_sym } => target_sym,
        };
        match address {
            CodeRef::FnAddr(id) | CodeRef::Global(GlobalTarget::FnAddr(id)) => {
                addrs += usize::from(from_unit(*id));
            }
            CodeRef::BoxedEntry(id) | CodeRef::Global(GlobalTarget::BoxedEntry(id)) => {
                boxed += usize::from(from_unit(*id));
            }
            _ => {}
        }
    }
    eprintln!(
        "unit-slots unit_declared={} unit_appended={} calls_to_unit={calls} addresses_of_unit={addrs} boxed_entries_of_unit={boxed}",
        count(declared),
        count(appended),
    );
}

/// What placing a unit adds to the program's tables besides functions.
#[derive(Default)]
pub struct Placed {
    pub strings: Vec<UserStringEntry>,
    pub data_globals: Vec<UserDataGlobalEntry>,
    pub fn_names: Vec<UserFnNameEntry>,
    /// What the link's judgments read off each placed function that
    /// the program's SSA does not hold.
    pub facts: Vec<PlacedFacts>,
}

/// The judgment facts of one placed function of the unit.
pub struct PlacedFacts {
    pub slot: usize,
    pub symbol: String,
    pub facts: FnFacts,
}

/// Place the unit `module` links, if any, into `funcs` (indexed by
/// `FuncId`, the program's functions compiled), adding each placed
/// function's loops to `looped`. The build stops on a unit that does
/// not check out against the program.
pub(super) fn place<F: torajs_link::format::ObjectFormat>(
    module: &Module,
    isa: torajs_target::Isa,
    funcs: &mut Vec<LinkFn>,
    kinds: &mut Vec<Slot<'_>>,
    looped: &mut Vec<(usize, Vec<(u32, u32)>)>,
) -> Placed {
    let Some(bytes) = &module.linked_unit else {
        return Placed::default();
    };
    let view = linked_view(bytes);
    let runtime_names: HashSet<_> = module
        .funcs
        .iter()
        .filter(|f| f.origin.is_kernel() && f.is_declaration())
        .map(|f| f.name.as_str())
        .collect();
    assert!(
        view.rows::<FunctionRow>()
            .all(|row| !runtime_names.contains(row.symbol)),
        "a linked unit defines a runtime declaration"
    );
    let slots = slots(&view, module, funcs);
    if let Err(e) = check::unit::<F>(&view, module, isa, &slots) {
        stop(&e);
    }
    let mut placed = Placed::default();
    let mut strings = Strings::of(module);
    let report_refs = std::env::var_os("TORAJS_UNIT_STUB_DIAG").is_some();
    let (mut runtime_refs, mut program_refs) = (0, 0);
    kinds.resize_with(funcs.len(), || Slot::Unit);
    for (u, slot) in slots.iter().enumerate() {
        let Some(slot) = *slot else { continue };
        let row = view.row::<FunctionRow>(u);
        let relocs = (view.rows_in::<RelocRow>(row.relocs))
            .inspect(|r| {
                if report_refs {
                    match r.target {
                        RelocTargetRef::Runtime(_) => runtime_refs += 1,
                        RelocTargetRef::Program(_) => program_refs += 1,
                        _ => {}
                    }
                }
            })
            .map(|r| reloc::<F>(&view, &slots, &mut strings, r))
            .collect();
        let f = &mut funcs[slot];
        kinds[slot] = Slot::Unit;
        f.name = program_symbol(ProgramName::Fn {
            name: SsaName::unit_function(row),
            local: false,
        });
        f.bytes = row.code.to_vec();
        f.relocs = relocs;
        f.frame = frame(&row.frame);
        let loops: Vec<(u32, u32)> = (view.rows_in::<fmt::Loop>(row.loops))
            .map(|l| (l.start, l.end))
            .collect();
        if !loops.is_empty() {
            looped.push((slot, loops));
        }
    }
    for d in view.rows::<DataRow>() {
        if !d.init.is_empty() {
            stop(&format!("data global `{}` has initial bytes", d.name));
        }
        placed.data_globals.push(UserDataGlobalEntry {
            sym: program_symbol(ProgramName::Data(SsaName::unit_data(d))),
            size: d.size,
            align_log2: d.align.trailing_zeros() as u8,
        });
    }
    if view.count(fmt::Section::DataRelocs) != 0 {
        stop("a data global holds an address");
    }
    for n in view.rows::<FnNameRow>() {
        let Some(slot) = slots[n.func as usize] else {
            continue;
        };
        let name = strings.intern(&StringLiteral::encode_from_str(n.name));
        let source = n.source.map(|s| {
            let row = view.row::<StringRow>(s as usize);
            (strings.unit(&view, s), row.length)
        });
        placed.fn_names.push(UserFnNameEntry {
            func_id: FuncId(slot as u32),
            name_ptr_sym: program_symbol(ProgramName::StrLit(name as u32))
                .symbol()
                .clone(),
            name_len: n.name.chars().count() as u32,
            arity: n.arity,
            src_ptr_sym: source.map(|(s, _)| {
                program_symbol(ProgramName::StrLit(s as u32))
                    .symbol()
                    .clone()
            }),
            src_len: source.map_or(0, |(_, len)| len),
        });
    }
    placed.strings = strings.added;
    placed.facts = facts(&view, &slots);
    if report_refs {
        eprintln!("unit-targets runtime={runtime_refs} program={program_refs}");
    }
    placed
}

/// Whether the class cells stay in their inits in every function of
/// the unit `module` links that the program places (the unit's
/// [`CELLS_ESCAPE`] fact);
/// true without a unit.
pub fn unit_cells_private(module: &Module) -> bool {
    let Some(bytes) = &module.linked_unit else {
        return true;
    };
    let view = linked_view(bytes);
    let Some(fact) = view.rows::<ScanFactRow>().find(|f| f.name == CELLS_ESCAPE) else {
        stop("it records no class cell judgment");
    };
    let placed = reached(&view, &declared(module));
    (fact.data.as_chunks::<4>().0.iter())
        .map(|&w| u32::from_le_bytes(w) as usize)
        .all(|u| !placed.get(u).copied().unwrap_or(true))
}

/// The unit the program links: the front end read it as a unit when
/// it took the unit's tags, so its rows are not checked again.
fn linked_view(bytes: &[u8]) -> UnitView<'_> {
    UnitView::accepted(bytes).unwrap_or_else(|e| stop(&format!("{e}")))
}

fn stop(why: &str) -> ! {
    eprintln!("error: the linked unit does not fit the program: {why}");
    std::process::exit(1);
}

/// The program's declarations, by name, that the unit may fill.
fn declared(module: &Module) -> HashMap<&str, usize> {
    module
        .unit_code
        .iter()
        .map(|id| (id.0 as usize, &module.funcs[id.0 as usize]))
        .filter(|(_, f)| f.is_declaration())
        .map(|(i, f)| (f.name.as_str(), i))
        .collect()
}

/// By the unit's function index: whether the program places it, as the
/// program declares it or a placed function's code reaches it.
fn reached(view: &UnitView, declared: &HashMap<&str, usize>) -> Vec<bool> {
    let rows = || view.rows::<FunctionRow>();
    let mut on: Vec<bool> = rows().map(|r| declared.contains_key(r.symbol)).collect();
    let mut work: Vec<usize> = (0..on.len()).filter(|&u| on[u]).collect();
    while let Some(u) = work.pop() {
        for r in view.rows_in::<RelocRow>(view.row::<FunctionRow>(u).relocs) {
            if let RelocTargetRef::Func(j) | RelocTargetRef::BoxedEntry(j) = r.target
                && !on[j as usize]
            {
                on[j as usize] = true;
                work.push(j as usize);
            }
        }
    }
    on
}

/// Where each function of the unit lands among the program's, by the
/// unit's function index: the program's declaration of its name, or a
/// new slot after the program's functions; `None` when not placed.
fn slots(view: &UnitView, module: &Module, funcs: &mut Vec<LinkFn>) -> Vec<Option<usize>> {
    let declared = declared(module);
    let on = reached(view, &declared);
    (view.rows::<FunctionRow>().zip(on))
        .map(|(row, on)| {
            on.then(|| {
                declared.get(row.symbol).copied().unwrap_or_else(|| {
                    funcs.push(LinkFn {
                        name: program_symbol(ProgramName::Fn {
                            name: SsaName::unit_function(row),
                            local: false,
                        }),
                        bytes: Vec::new(),
                        relocs: Vec::new(),
                        frame: FrameLayout::leaf_no_spill(),
                        exported: false,
                    });
                    funcs.len() - 1
                })
            })
        })
        .collect()
}

/// The relocation `r` of the unit's code in the program's terms.
fn reloc<F: torajs_link::format::ObjectFormat>(
    view: &UnitView,
    slots: &[Option<usize>],
    strings: &mut Strings,
    r: RelocRow,
) -> Reloc {
    let slot = |j: u32| slots[j as usize].expect("a reached function has a slot");
    let kind = if r.kind == fmt::RelocKind::CallSite {
        let target = match r.target {
            RelocTargetRef::Func(j) => CallTarget::Func(torajs_core::ssa::FuncId(slot(j) as u32)),
            RelocTargetRef::Runtime(name) => CallTarget::Extern(F::c_symbol(name)),
            RelocTargetRef::Program(name) => CallTarget::Extern(unit_program_reference::<F>(name)),
            other => stop(&format!("a call to {other:?}")),
        };
        RelocKind::CallSite { target }
    } else {
        let sym = match r.target {
            RelocTargetRef::Func(j) => program_symbol(ProgramName::FnAddr(slot(j) as u32))
                .symbol()
                .clone(),
            RelocTargetRef::BoxedEntry(j) => {
                program_symbol(ProgramName::BoxedEntry(slot(j) as u32))
                    .symbol()
                    .clone()
            }
            RelocTargetRef::StaticStr(s) => {
                program_symbol(ProgramName::StrLit(strings.unit(view, s) as u32))
                    .symbol()
                    .clone()
            }
            RelocTargetRef::DynStr(s) => {
                program_symbol(ProgramName::StrDyn(strings.unit(view, s) as u32))
                    .symbol()
                    .clone()
            }
            RelocTargetRef::Data(d) => program_symbol(ProgramName::Data(SsaName::unit_data(
                view.row::<DataRow>(d as usize),
            )))
            .symbol()
            .clone(),
            RelocTargetRef::Runtime(name) => F::c_symbol(name),
            RelocTargetRef::Program(name) => unit_program_reference::<F>(name),
        };
        match r.kind {
            fmt::RelocKind::Page21 => RelocKind::Page21 { target_sym: sym },
            fmt::RelocKind::PageOff12 => RelocKind::PageOff12 { target_sym: sym },
            fmt::RelocKind::Pc32 => RelocKind::Pc32 { target_sym: sym },
            fmt::RelocKind::AbsPtr64 => RelocKind::AbsPtr64 { target_sym: sym },
            fmt::RelocKind::CallSite => unreachable!("matched above"),
        }
    };
    Reloc {
        byte_offset: r.offset,
        kind,
    }
}

/// The judgment facts of each placed function the unit records.
fn facts(view: &UnitView, slots: &[Option<usize>]) -> Vec<PlacedFacts> {
    let Some(fact) = view
        .rows::<ScanFactRow>()
        .find(|f| f.name == link_facts::FACT)
    else {
        stop("it records no judgment facts");
    };
    let read = link_facts::decode(fact.data).unwrap_or_else(|e| stop(&e));
    read.into_iter()
        .filter_map(|(u, facts)| {
            let slot = (*slots.get(u as usize)?)?;
            let symbol = view.row::<FunctionRow>(u as usize).symbol.to_string();
            Some(PlacedFacts {
                slot,
                symbol,
                facts,
            })
        })
        .collect()
}

fn frame(f: &fmt::Frame) -> FrameLayout {
    FrameLayout {
        alloca_bytes: f.alloca_bytes,
        callee_saved_gpr_mask: f.callee_saved_gpr_mask,
        callee_saved_fpr_mask: f.callee_saved_fpr_mask,
        fpr_save_bytes: f.fpr_save_bytes,
        uses_calls: f.uses_calls,
        zeroed: (f.zeroed).map(|g| torajs_codegen::reg::Gpr::from_number(g as u8)),
        in_slots: f.in_slots,
        pops: f.pops,
    }
}

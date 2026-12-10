//! The program's own COFF object, written from a [`LinkConfig`] for
//! the PE link to load whole next to the runtime archives:
//!
//! - `.text`: the user functions, each on the x64 function alignment,
//!   then the relative tables (vtables, the `.then` / `.catch` twin
//!   table, the suspended frames' descriptors) on 8 bytes. A relative
//!   slot holds `fn - table`, both in this one section, which the link
//!   places whole, so the value is final here and needs no relocation
//!   (x64 COFF has no 64-bit relative one).
//! - `.rdata`: the string literals and the pointer tables (class
//!   layouts, the fn-name and class-name tables, baked regexes), each
//!   pointer slot an `IMAGE_REL_AMD64_ADDR64` the link turns into a
//!   base relocation.
//! - `.bss`: the data globals.
//! - `.xdata` / `.pdata`: the functions' unwind data.
//!
//! A user function's call or address into `.text` is resolved here;
//! one into `.rdata` or `.bss` is an `IMAGE_REL_AMD64_REL32` to that
//! section's symbol, and one to anything else a `REL32` to an undefined
//! external.
//!
//! Only what a runtime member reaches by name is external: the entry,
//! the exported functions and the tables the runtime reads. Every
//! other definition has no symbol of its own: the link indexes this
//! object first, so a program function or data global named like a
//! runtime or C library definition (`pow`) and written external would
//! take every member's reference to that name.
//!
//! The elide's rewrites are not applied: every elidable site keeps the
//! call it was compiled with and no guarded stub is added. Only a PE
//! link writes this object.

mod data;
mod text;

#[cfg(test)]
pub(crate) mod tests;

use std::collections::HashMap;

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind};
use crate::symbol::{LinkerOwn, RowName, Symbol};
use torajs_codegen::isa::X86_64Win64;

use crate::coff::unwind::FunctionTable;
use crate::coff::write::object::{Object, RDATA, TEXT, Target};
use crate::fn_addr_syms::fn_addr_alias_index;
use crate::format::ObjectFormat;
use crate::link_config::LinkConfig;
use crate::link_defs::{self, Kind, PlacedDef};

/// Where the layouts below put `.text` and `.rdata`: apart, so a
/// pointer slot's target names its section by its range. The object's
/// fields hold offsets from the section, never these addresses.
const TEXT_AT: u64 = 1 << 32;
const RDATA_AT: u64 = 2 << 32;

/// A section of the object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sec {
    Text,
    Rdata,
    Bss,
}

/// Where a name a user function reaches lands.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place<'c> {
    /// `off` bytes into section `sec` of the object.
    In(Sec, u32),
    /// A definition of another input.
    Extern(&'c Symbol),
}

/// A relocation of the object before section numbers and rows exist.
#[derive(Debug, PartialEq, Eq)]
struct Reloc {
    at: u32,
    kind: u16,
    to: To,
}

#[derive(Debug, PartialEq, Eq)]
enum To {
    Sec(Sec),
    Name(Symbol),
}

/// The object `cfg`'s program links from.
///
/// # Panics
///
/// On an AArch64 relocation in `cfg.funcs`, which a link entry rejects
/// up front ([`crate::isa_relocs::check_relocs`]); when `cfg.entry` is
/// no function with a body; when a table slot names a function
/// without one.
pub fn write_program_object<F: ObjectFormat>(cfg: &LinkConfig<F>) -> Vec<u8> {
    write_program_object_with_defs(cfg, None)
}

pub(crate) fn write_program_object_with_defs<F: ObjectFormat>(
    cfg: &LinkConfig<F>,
    definitions: Option<&mut Vec<ObjectDefinition>>,
) -> Vec<u8> {
    // a relocatable object cannot carry the table's absolute addresses
    assert!(
        cfg.sym_table.is_empty(),
        "a PE program object takes no symbol table"
    );
    let text = text::lay(cfg);
    let mut data = data::lay(cfg, &text.fn_vaddrs(), definitions.is_some());
    let places = Places::new(&cfg.funcs, &text.fn_offs, text.syms().chain(data.syms()));
    assert!(
        places.by_name.contains_key(cfg.entry.spelled()),
        "the entry {} is no function with a body",
        cfg.entry
    );
    let (code, code_relocs) = text.bytes(cfg, &places);
    let data_relocs = std::mem::take(&mut data.relocs);

    let mut o = Object::default();
    // each section's number and the row of its symbol
    let mut sections = HashMap::new();
    let s = o.section(".text", TEXT, text::FN_ALIGN, code);
    sections.insert(
        Sec::Text,
        (
            s,
            o.define(RowName::Linker(LinkerOwn::CoffText), s, 0, false, false),
        ),
    );
    if !data.rdata.is_empty() {
        let s = o.section(".rdata", RDATA, 8, std::mem::take(&mut data.rdata));
        sections.insert(
            Sec::Rdata,
            (
                s,
                o.define(RowName::Linker(LinkerOwn::CoffRdata), s, 0, false, false),
            ),
        );
    }
    if let Some((size, align)) = data.bss {
        let s = o.bss(".bss", align, size);
        sections.insert(
            Sec::Bss,
            (
                s,
                o.define(RowName::Linker(LinkerOwn::CoffBss), s, 0, false, false),
            ),
        );
    }
    let target = |to: To| match to {
        To::Sec(s) => Target::Row(sections[&s].1),
        To::Name(n) => Target::named(RowName::Ours(&n)),
    };
    for (sec, relocs) in [(Sec::Text, code_relocs), (Sec::Rdata, data_relocs)] {
        for r in relocs {
            o.reloc(sections[&sec].0, r.at, r.kind, target(r.to));
        }
    }
    let faces = (text.faces(cfg))
        .chain(text.table_faces())
        .chain(data.faces());
    for (name, sec, off, function) in faces {
        o.define(RowName::Ours(name), sections[&sec].0, off, true, function);
    }
    let unwind = unwind(&cfg.funcs, &text.fn_offs, &target(To::Sec(Sec::Text)));
    if !unwind.entries.is_empty() {
        o.function_table(unwind);
    }
    if let Some(definitions) = definitions {
        collect_definitions(cfg, &text, data.definitions, &sections, definitions);
    }
    o.bytes()
}

/// An object's named definition, before the linker assigns its section an address.
pub(crate) struct ObjectDefinition {
    pub section: u32,
    offset: u64,
    kind: Kind,
    name: String,
    size: u64,
}

impl ObjectDefinition {
    pub(crate) fn place(self, section_address: u64) -> PlacedDef<'static> {
        PlacedDef::new(
            self.kind,
            self.name,
            section_address + self.offset,
            self.size,
        )
    }
}

fn collect_definitions<F>(
    cfg: &LinkConfig<F>,
    text: &text::Text,
    data: Vec<(Sec, PlacedDef<'static>)>,
    sections: &HashMap<Sec, (u16, u32)>,
    out: &mut Vec<ObjectDefinition>,
) {
    let functions = cfg.funcs.iter().zip(&text.fn_offs).filter_map(|(f, &off)| {
        let address = TEXT_AT + u64::from(off?);
        Some(PlacedDef::new(
            Kind::Function,
            f.name.spelled(),
            address,
            f.bytes.len() as u64,
        ))
    });
    let text = functions
        .chain(link_defs::vtables(&text.vtables))
        .map(|def| (Sec::Text, def.into_owned()));
    out.extend(text.chain(data).map(|(sec, def)| {
        let base = match sec {
            Sec::Text => TEXT_AT,
            Sec::Rdata => RDATA_AT,
            Sec::Bss => 0,
        };
        ObjectDefinition {
            section: u32::from(sections[&sec].0),
            offset: def.vaddr - base,
            kind: def.kind,
            name: def.name.into_owned(),
            size: def.size,
        }
    }));
}

/// The function table of the functions with bodies, each at its
/// offset from `text`.
fn unwind(funcs: &[CompiledFunction], offs: &[Option<u32>], text: &Target) -> FunctionTable {
    let mut t = FunctionTable::default();
    for (f, off) in funcs.iter().zip(offs) {
        if let Some(off) = *off {
            let prologues = X86_64Win64::prologues(&f.frame, f.bytes.len() as u32);
            t.add(text, off, &prologues);
        }
    }
    t
}

/// Where each name a user function reaches lands, looked up as the
/// other formats' links look it up: a function with a body by name
/// (the first of the name), a fn address alias, a table or data
/// global, else another input's definition.
struct Places<'c> {
    funcs: &'c [CompiledFunction],
    offs: &'c [Option<u32>],
    by_name: HashMap<&'c str, u32>,
    /// The tables' names, then the data globals', a later one taking a
    /// name from an earlier.
    syms: HashMap<&'c str, (Sec, u32)>,
}

impl<'c> Places<'c> {
    fn new(
        funcs: &'c [CompiledFunction],
        offs: &'c [Option<u32>],
        syms: impl Iterator<Item = (&'c str, Sec, u32)>,
    ) -> Self {
        let mut by_name = HashMap::with_capacity(funcs.len());
        for (f, off) in funcs.iter().zip(offs) {
            if let Some(off) = *off {
                by_name.entry(f.name.spelled()).or_insert(off);
            }
        }
        let syms = syms.map(|(n, s, off)| (n, (s, off))).collect();
        Places {
            funcs,
            offs,
            by_name,
            syms,
        }
    }

    /// Function `i`'s body. A declaration slot reaches the runtime through
    /// an extern relocation, never here: binding it by name would let a
    /// broken invariant land on a runtime definition silently.
    fn func(&self, i: usize) -> Place<'c> {
        match self.offs[i] {
            Some(off) => Place::In(Sec::Text, off),
            None => panic!(
                "function {i} ({}) is referenced but has no body",
                self.funcs[i].name
            ),
        }
    }

    fn named(&self, symbol: &'c Symbol) -> Place<'c> {
        let name = symbol.spelled();
        if let Some(&off) = self.by_name.get(name) {
            return Place::In(Sec::Text, off);
        }
        if let Some(i) = fn_addr_alias_index(name).filter(|&i| i < self.funcs.len()) {
            return self.func(i);
        }
        match self.syms.get(name) {
            Some(&(s, off)) => Place::In(s, off),
            None => Place::Extern(symbol),
        }
    }

    /// Where the relocation `kind` reaches.
    fn of(&self, kind: &'c RelocKind) -> Place<'c> {
        match kind {
            RelocKind::CallSite {
                target: CallTarget::Func(f),
            } => self.func(f.0 as usize),
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            }
            | RelocKind::Pc32 { target_sym: name }
            | RelocKind::AbsPtr64 { target_sym: name } => self.named(name),
            RelocKind::Page21 { .. } | RelocKind::PageOff12 { .. } => {
                unreachable!("aarch64 relocation past isa_relocs::check_relocs: {kind:?}")
            }
        }
    }
}

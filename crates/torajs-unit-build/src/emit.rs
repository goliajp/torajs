//! A compiled unit as the export data a program links against
//! ([`torajs_unit::Unit`]): its functions' machine code, frames and
//! relocations, its strings, data globals, class, field and method
//! rows, its exports, its init and its tags.
//!
//! The unit's private functions and data globals are named under its
//! prefix (`__tb_<module>__`), so no program symbol can take one; its
//! entries (`Module::unit_entries`) and their boxed adapters keep the
//! names a program's declarations of them spell.

use std::collections::HashMap;

use torajs_codegen::reloc::{CallTarget, RelocKind};
use torajs_core::ssa::{ClassLayoutMeta, FuncId, Module, Type};
use torajs_rtimage::image::Image;
use torajs_unit as fmt;

use crate::emit_rows::{Rows, anon};
use crate::refs::{Names, RefClass};
use crate::unit::Unit;

/// The export data of `unit`, compiled against the runtime `image`;
/// `Err` names a relocation no kind covers or a row whose function the
/// unit does not define.
pub fn emit(unit: &Unit, image: &[u8]) -> Result<fmt::Unit, String> {
    let image = Image::parse(image).expect("the runtime image this tr carries parses");
    let m = &unit.module;
    let at = Ids::of(unit);
    let names = Names::of(m, &image);
    let mut functions = Vec::with_capacity(unit.funcs.len());
    for ((id, cf), loops) in unit.funcs.iter().zip(&unit.loops) {
        let relocs = (cf.relocs.iter())
            .map(|r| at.reloc(&names, r))
            .collect::<Result<_, _>>()?;
        functions.push(fmt::Function {
            symbol: at.symbol(*id),
            code: cf.bytes.clone(),
            frame: frame(&cf.frame),
            loops: (loops.iter())
                .map(|&(start, end)| fmt::Loop { start, end })
                .collect(),
            relocs,
        });
    }
    let mut rows = Rows::new(&at, m, &unit.surface);
    let base = unit.spec.tag_base as usize;
    let owned: &[ClassLayoutMeta] = m.class_layouts.get(base..).unwrap_or_default();
    let rows_of = |e: String| format!("a class or method row: {e}");
    let (classes, methods) = rows.classes(owned, base as u32).map_err(rows_of)?;
    let data = (m.data_globals.iter())
        .map(|g| data_global(&mut rows, &unit.spec.prefix(), &g.name, g.ty))
        .collect();
    let exports = (rows.exports(&classes)).map_err(|e| format!("an export row: {e}"))?;
    let init = at.by_name(&unit.spec.init_name())?;
    Ok(fmt::Unit {
        name: unit.spec.module.clone(),
        isa: isa(unit.target),
        format: format(unit.target),
        target_facts: format!("{:?}", m.target).into_bytes(),
        source_hash: torajs_crypto::sha2::sha256(unit.surface.ast.source.as_bytes()),
        tags: base as u32 + 1..m.class_layouts.len() as u32 + 1,
        deps: Vec::new(),
        init,
        exports,
        anon_layouts: anon(m, owned, base as u32),
        types: rows.types,
        signatures: Vec::new(),
        classes,
        methods,
        data,
        data_relocs: Vec::new(),
        strings: (m.strings.iter())
            .map(|s| fmt::LitString {
                bytes: s.bytes.clone(),
                is_latin1: s.is_latin1,
                length: s.length,
            })
            .collect(),
        // a row of a function lowering only declared names an address
        // no code of the unit can produce: the census found no reference
        // to one it could not sort
        fn_names: (m.fn_name_globals.iter())
            .filter_map(|e| {
                at.index.get(&e.fn_id).map(|&func| fmt::FnName {
                    func,
                    name: e.name.lossy().into_owned(),
                })
            })
            .collect(),
        functions,
        scan_facts: Vec::new(),
    })
}

/// The unit's functions by index, and the names they go by.
pub(crate) struct Ids<'a> {
    module: &'a Module,
    index: HashMap<FuncId, u32>,
    by_name: HashMap<&'a str, u32>,
    /// The functions that keep their names.
    kept: Vec<bool>,
    prefix: String,
}

impl<'a> Ids<'a> {
    fn of(unit: &'a Unit) -> Self {
        let m = &unit.module;
        let index: HashMap<FuncId, u32> = (unit.funcs.iter().enumerate())
            .map(|(k, (id, _))| (*id, k as u32))
            .collect();
        let by_name = (unit.funcs.iter().enumerate())
            .map(|(k, (id, _))| (m.func_name(*id), k as u32))
            .collect();
        let entries: Vec<&str> = m.unit_entries.iter().map(|f| m.func_name(*f)).collect();
        let kept = (unit.funcs.iter())
            .map(|(id, _)| {
                let name = m.func_name(*id);
                let body = name.strip_prefix("__boxed_").unwrap_or(name);
                entries.contains(&body)
            })
            .collect();
        Ids {
            module: m,
            index,
            by_name,
            kept,
            prefix: unit.spec.prefix(),
        }
    }

    fn symbol(&self, id: FuncId) -> String {
        let name = self.module.func_name(id);
        if self.kept[self.index[&id] as usize] {
            name.to_string()
        } else {
            format!("{}{name}", self.prefix)
        }
    }

    /// The index of `id`, a function with a body.
    pub(crate) fn func(&self, id: FuncId) -> Result<u32, String> {
        (self.index.get(&id).copied())
            .ok_or_else(|| format!("`{}` has no body in the unit", self.module.func_name(id)))
    }

    /// The index of the function `name`, which has a body.
    pub(crate) fn by_name(&self, name: &str) -> Result<u32, String> {
        (self.by_name.get(name).copied()).ok_or_else(|| format!("`{name}` has no body in the unit"))
    }

    pub(crate) fn lookup(&self, name: &str) -> Option<u32> {
        self.by_name.get(name).copied()
    }

    fn reloc(&self, names: &Names, r: &torajs_codegen::reloc::Reloc) -> Result<fmt::Reloc, String> {
        let class = names.class_of(&r.kind)?;
        let (kind, target) = match &r.kind {
            RelocKind::CallSite { target } => (fmt::RelocKind::CallSite, self.call(class, target)?),
            RelocKind::Page21 { target_sym } => {
                (fmt::RelocKind::Page21, self.addr(class, target_sym)?)
            }
            RelocKind::PageOff12 { target_sym } => {
                (fmt::RelocKind::PageOff12, self.addr(class, target_sym)?)
            }
            RelocKind::Pc32 { target_sym } => (fmt::RelocKind::Pc32, self.addr(class, target_sym)?),
            RelocKind::AbsPtr64 { target_sym } => {
                (fmt::RelocKind::AbsPtr64, self.addr(class, target_sym)?)
            }
        };
        Ok(fmt::Reloc {
            offset: r.byte_offset,
            kind,
            target,
        })
    }

    fn call(&self, class: RefClass, target: &CallTarget) -> Result<fmt::RelocTarget, String> {
        Ok(match target {
            CallTarget::Func(f) if class == RefClass::Call => {
                fmt::RelocTarget::Func(self.func(*f)?)
            }
            CallTarget::Func(f) => fmt::RelocTarget::Name(self.module.func_name(*f).to_string()),
            CallTarget::Extern(name) => fmt::RelocTarget::Name(name.clone()),
        })
    }

    fn addr(&self, class: RefClass, sym: &str) -> Result<fmt::RelocTarget, String> {
        let indexed = |prefix: &str| (sym.strip_prefix(prefix)).and_then(|n| n.parse::<u32>().ok());
        let m = self.module;
        Ok(match class {
            RefClass::FnAddr => match (indexed("__torajs_fn_"), indexed("__torajs_boxed_")) {
                (Some(n), _) => fmt::RelocTarget::Func(self.func(FuncId(n))?),
                (_, Some(n)) => fmt::RelocTarget::BoxedEntry(self.func(FuncId(n))?),
                _ => fmt::RelocTarget::Func(self.by_name(sym)?),
            },
            RefClass::Str => match indexed("__torajs_str_lit_") {
                Some(n) => fmt::RelocTarget::StaticStr(n),
                None => fmt::RelocTarget::DynStr(indexed("__torajs_str_dyn_").expect("a string")),
            },
            RefClass::DataGlobal => {
                let i = m.data_globals.iter().position(|g| g.name == sym);
                fmt::RelocTarget::Data(i.expect("the census found it") as u32)
            }
            RefClass::FnCell => fmt::RelocTarget::Name(format!("{}{sym}", self.prefix)),
            // named by a per-module index the program would reuse for its own
            RefClass::FrameDesc | RefClass::BakedRegex | RefClass::ThenTwins => {
                return Err(format!("{sym}: a unit cannot carry it yet"));
            }
            // a declaration's `__torajs_fn_<n>` binds by its name
            _ => match indexed("__torajs_fn_").or_else(|| indexed("__torajs_boxed_")) {
                Some(n) => fmt::RelocTarget::Name(m.func_name(FuncId(n)).to_string()),
                None => fmt::RelocTarget::Name(sym.to_string()),
            },
        })
    }
}

fn data_global(rows: &mut Rows, prefix: &str, name: &str, ty: Type) -> fmt::DataGlobal {
    let (size, align) = match ty {
        Type::Void => panic!("a data global of type void"),
        Type::I32 => (4, 4),
        _ => (8, 8),
    };
    fmt::DataGlobal {
        name: format!("{prefix}{name}"),
        size,
        align,
        init: Vec::new(),
        ty: Some(rows.ty(&format!("{ty:?}"))),
    }
}

fn frame(f: &torajs_codegen::frame::FrameLayout) -> fmt::Frame {
    fmt::Frame {
        alloca_bytes: f.alloca_bytes,
        callee_saved_gpr_mask: f.callee_saved_gpr_mask,
        callee_saved_fpr_mask: f.callee_saved_fpr_mask,
        fpr_save_bytes: f.fpr_save_bytes,
        uses_calls: f.uses_calls,
        zeroed: f.zeroed.map(|g| u32::from(g.number())),
        in_slots: f.in_slots,
        pops: f.pops,
    }
}

fn isa(t: torajs_target::Target) -> fmt::Isa {
    match t.isa() {
        torajs_target::Isa::Aarch64 => fmt::Isa::Aarch64,
        torajs_target::Isa::X86_64 => fmt::Isa::X86_64,
        torajs_target::Isa::Wasm32 => fmt::Isa::Wasm32,
    }
}

fn format(t: torajs_target::Target) -> fmt::Format {
    match t.format() {
        torajs_target::Format::MachO => fmt::Format::MachO,
        torajs_target::Format::Elf64 => fmt::Format::Elf64,
        torajs_target::Format::Pe => fmt::Format::Pe,
        torajs_target::Format::WasmComponent => fmt::Format::WasmComponent,
    }
}

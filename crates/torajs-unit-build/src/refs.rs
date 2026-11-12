//! What each relocation of a compiled unit names, sorted by how a
//! program linking the unit will bind it: by the unit's own index
//! (moved by where the unit lands among the program's), by the
//! runtime's symbol, by a name the unit prefixes as its own, by a name
//! the program defines, or not at all yet.

use torajs_codegen::CompiledFunction;
use torajs_codegen::reloc::{CallTarget, RelocKind};
use torajs_core::ssa::{FuncId, Module, THEN_TWINS_TABLE};
use torajs_rtimage::image::Image;

/// The kinds of reference, in the order [`Census::counts`] keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefClass {
    /// A call to a function of the unit.
    Call,
    /// The address of a function of the unit with a body, by its
    /// `__torajs_fn_<n>` / `__torajs_boxed_<n>` alias or by its name.
    FnAddr,
    /// A string literal of the unit.
    Str,
    /// A call to a runtime declaration, or its address.
    RuntimeCall,
    /// The address of a runtime static.
    RuntimeStatic,
    /// A data global of the unit.
    DataGlobal,
    /// A function-value cell (`__fncell_*`) the unit does not define
    /// as a data global.
    FnCell,
    /// A function each program's link synthesizes for itself.
    Synthesized,
    /// A class's vtable (`__vtable_<C>`), the program's to lay out.
    Vtable,
    /// A `__vd_` declaration, bound by the program to the body that
    /// answers it.
    VdDecl,
    /// An async frame descriptor.
    FrameDesc,
    /// A baked regex.
    BakedRegex,
    /// The `.then` twin table.
    ThenTwins,
}

pub const CLASSES: [RefClass; 13] = [
    RefClass::Call,
    RefClass::FnAddr,
    RefClass::Str,
    RefClass::RuntimeCall,
    RefClass::RuntimeStatic,
    RefClass::DataGlobal,
    RefClass::FnCell,
    RefClass::Synthesized,
    RefClass::Vtable,
    RefClass::VdDecl,
    RefClass::FrameDesc,
    RefClass::BakedRegex,
    RefClass::ThenTwins,
];

/// The relocations of a unit by kind, and those no kind covers.
#[derive(Debug, Default)]
pub struct Census {
    /// Indexed like [`CLASSES`].
    pub counts: [usize; 13],
    /// The target of each relocation no kind covers.
    pub unclassified: Vec<String>,
}

/// Sort every relocation of `funcs`, compiled from `module`; `image` is
/// the runtime image a program built for the same target links against.
pub fn census(module: &Module, funcs: &[(FuncId, CompiledFunction)], image: &[u8]) -> Census {
    let image = Image::parse(image).expect("the runtime image this tr carries parses");
    let names = Names::of(module, &image);
    let mut out = Census::default();
    for r in funcs.iter().flat_map(|(_, cf)| &cf.relocs) {
        match names.class_of(&r.kind) {
            Ok(c) => out.counts[CLASSES.iter().position(|k| *k == c).expect("listed")] += 1,
            Err(name) => out.unclassified.push(name),
        }
    }
    out
}

/// What a name means in the unit.
pub(crate) struct Names<'a> {
    module: &'a Module,
    image: &'a Image<'a>,
}

impl<'a> Names<'a> {
    pub(crate) fn of(module: &'a Module, image: &'a Image<'a>) -> Self {
        Names { module, image }
    }

    /// The kind of what a relocation names; `Err` the name no kind
    /// covers.
    pub(crate) fn class_of(&self, kind: &RelocKind) -> Result<RefClass, String> {
        match kind {
            RelocKind::CallSite { target } => self.call(target),
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => self.address(target_sym),
        }
    }

    fn call(&self, target: &CallTarget) -> Result<RefClass, String> {
        match target {
            CallTarget::Func(f) => {
                let callee = &self.module.funcs[f.0 as usize];
                if !callee.is_declaration() {
                    return Ok(RefClass::Call);
                }
                self.declared(callee.name.as_str())
            }
            CallTarget::Extern(name) => self.declared(name),
        }
    }

    /// A function the unit only declares, by its name: tr build binds
    /// a call to it, or its `__torajs_fn_<n>` address, by that name.
    fn declared(&self, name: &str) -> Result<RefClass, String> {
        if name.starts_with("__vd_") {
            return Ok(RefClass::VdDecl);
        }
        if SYNTHESIZED.contains(&name) {
            return Ok(RefClass::Synthesized);
        }
        if self.in_runtime(name) {
            return Ok(RefClass::RuntimeCall);
        }
        Err(name.to_string())
    }

    fn address(&self, sym: &str) -> Result<RefClass, String> {
        let indexed =
            |prefix: &str| (sym.strip_prefix(prefix)).and_then(|n| n.parse::<usize>().ok());
        let m = self.module;
        let fn_index = indexed("__torajs_fn_").or_else(|| indexed("__torajs_boxed_"));
        let class = if let Some(n) = fn_index {
            // the code generator spells a declaration's address by its
            // index too; tr build renames it to the declared name
            let f = &m.funcs[n];
            if f.is_declaration() {
                return self.declared(f.name.as_str());
            }
            RefClass::FnAddr
        } else if indexed("__torajs_str_lit_").is_some() || indexed("__torajs_str_dyn_").is_some() {
            RefClass::Str
        } else if indexed("__torajs_baked_regex_").is_some() {
            RefClass::BakedRegex
        } else if m.data_globals.iter().any(|g| g.name == sym) {
            RefClass::DataGlobal
        } else if sym.starts_with("__fncell_") {
            RefClass::FnCell
        } else if sym == THEN_TWINS_TABLE {
            RefClass::ThenTwins
        } else if sym.starts_with("__vtable_") {
            RefClass::Vtable
        } else if sym.starts_with("__vd_") {
            RefClass::VdDecl
        } else if m.suspend_fns.iter().any(|s| s.desc_sym == sym) {
            RefClass::FrameDesc
        } else if m
            .funcs
            .iter()
            .any(|f| !f.is_declaration() && f.name.as_str() == sym)
        {
            RefClass::FnAddr
        } else if self.in_runtime(sym) {
            RefClass::RuntimeStatic
        } else {
            return Err(sym.to_string());
        };
        Ok(class)
    }

    /// Whether the runtime defines `name`, under the spelling of either
    /// symbol convention.
    fn in_runtime(&self, name: &str) -> bool {
        let image = self.image;
        image.find_symbol(name).is_some() || image.find_symbol(&format!("_{name}")).is_some()
    }
}

/// The functions a program's link writes for it rather than takes
/// from the runtime: the object allocator hooks, bound to the
/// program's own class table.
const SYNTHESIZED: [&str; 2] = ["__torajs_obj_alloc", "__torajs_obj_drop_sized"];

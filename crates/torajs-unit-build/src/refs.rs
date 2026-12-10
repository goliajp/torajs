//! What each relocation of a compiled unit names, sorted by how a
//! program linking the unit will bind it: by the unit's own index
//! (moved by where the unit lands among the program's), by the
//! runtime's symbol, by a name the unit prefixes as its own, by a name
//! the program defines, by a name a unit this one is compiled against
//! defines, by a name only an optional runtime library defines, or not
//! at all yet.

use torajs_codegen::ModuleFunction;
use torajs_codegen::reloc::{AsmCallTarget as CallTarget, AsmRelocKind as RelocKind, CodeRef};
use torajs_core::ssa::{FuncId, GlobalTarget, Module};
use torajs_rtimage::image::{Image, parse_overlay};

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
    /// A function of a unit this one is compiled against, declared
    /// here by its name: the program links that unit too.
    LinkedUnit,
    /// A call to, or the address of, a name the default runtime image
    /// lacks and an overlay of it defines: a program linking the unit
    /// links that overlay too.
    Overlay,
}

pub const CLASSES: [RefClass; 15] = [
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
    RefClass::LinkedUnit,
    RefClass::Overlay,
];

/// The relocations of a unit by kind, and those no kind covers.
#[derive(Debug, Default)]
pub struct Census {
    /// Indexed like [`CLASSES`].
    pub counts: [usize; 15],
    /// The target of each relocation no kind covers.
    pub unclassified: Vec<String>,
    /// Each name of kind [`RefClass::Overlay`], once, sorted.
    pub overlay_names: Vec<String>,
}

/// Sort every relocation of `funcs`, compiled from `module`; `image` is
/// the runtime image a program built for the same target links against
/// and `overlays` its overlays.
pub fn census(
    module: &Module,
    funcs: &[(FuncId, ModuleFunction)],
    (image, overlays): (&[u8], &[&[u8]]),
) -> Census {
    let names = Names::of(module, image, overlays);
    let mut out = Census::default();
    for r in funcs.iter().flat_map(|(_, cf)| &cf.relocs) {
        match names.class_of(&r.kind) {
            Ok(c) => {
                out.counts[CLASSES.iter().position(|k| *k == c).expect("listed")] += 1;
                if c == RefClass::Overlay {
                    out.overlay_names.push(target_name(module, &r.kind));
                }
            }
            Err(name) => out.unclassified.push(name),
        }
    }
    out.overlay_names.sort();
    out.overlay_names.dedup();
    out
}

/// The name a relocation targets, a declaration by its own name.
fn target_name(module: &Module, kind: &RelocKind) -> String {
    let target = match kind {
        RelocKind::CallSite { target } => match target {
            CallTarget::Func(id) => return module.func_name(*id).to_string(),
            CallTarget::Extern(target) => target,
        },
        RelocKind::Page21 { target_sym }
        | RelocKind::PageOff12 { target_sym }
        | RelocKind::Pc32 { target_sym }
        | RelocKind::AbsPtr64 { target_sym } => target_sym,
    };
    match target {
        CodeRef::FnAddr(id)
        | CodeRef::BoxedEntry(id)
        | CodeRef::Global(GlobalTarget::FnAddr(id) | GlobalTarget::BoxedEntry(id)) => {
            module.func_name(*id).to_string()
        }
        _ => runtime_name(target)
            .expect("overlay relocation names a runtime symbol")
            .to_string(),
    }
}

/// What a name means in the unit.
pub(crate) struct Names<'a> {
    module: &'a Module,
    image: Image<'a>,
    /// The symbol index of each overlay of `image`.
    overlays: Vec<Image<'a>>,
}

impl<'a> Names<'a> {
    /// The names of `module`, compiled against the runtime `image` and
    /// its `overlays`, all embedded in this tr.
    pub(crate) fn of(module: &'a Module, image: &'a [u8], overlays: &[&'a [u8]]) -> Self {
        let image = Image::parse(image).expect("the runtime image this tr carries parses");
        let overlays = (overlays.iter())
            .map(|o| (parse_overlay(o).expect("an embedded overlay parses")).index())
            .collect();
        Names {
            module,
            image,
            overlays,
        }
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
                self.declared(*f)
            }
            CallTarget::Extern(target) => {
                let Some(name) = runtime_name(target) else {
                    return Err(target.legacy_name().into_owned());
                };
                self.runtime(name, true)
            }
        }
    }

    /// A function the unit only declares, by its name: tr build binds
    /// a call to it, or its `__torajs_fn_<n>` address, by that name.
    fn declared(&self, id: FuncId) -> Result<RefClass, String> {
        if self.module.fn_origin(id).is_vd_decl() {
            return Ok(RefClass::VdDecl);
        }
        if self.module.unit_code.contains(&id) {
            return Ok(RefClass::LinkedUnit);
        }
        self.runtime(self.module.func_name(id), true)
    }

    fn address(&self, target: &CodeRef) -> Result<RefClass, String> {
        match target {
            CodeRef::FnAddr(id)
            | CodeRef::BoxedEntry(id)
            | CodeRef::Global(GlobalTarget::FnAddr(id) | GlobalTarget::BoxedEntry(id)) => {
                if self.module.funcs[id.0 as usize].is_declaration() {
                    self.declared(*id)
                } else {
                    Ok(RefClass::FnAddr)
                }
            }
            CodeRef::Str(_) | CodeRef::StaticStr(_) => Ok(RefClass::Str),
            CodeRef::Global(GlobalTarget::Data(name)) => {
                if self
                    .module
                    .data_globals
                    .iter()
                    .any(|global| global.name == *name)
                {
                    Ok(RefClass::DataGlobal)
                } else {
                    Err(name.clone())
                }
            }
            CodeRef::Global(GlobalTarget::FnCell { .. }) => {
                let name = target.legacy_name();
                let defined = self
                    .module
                    .data_globals
                    .iter()
                    .any(|global| global.name == name);
                Ok(if defined {
                    RefClass::DataGlobal
                } else {
                    RefClass::FnCell
                })
            }
            CodeRef::Global(GlobalTarget::Vtable(_)) => Ok(RefClass::Vtable),
            CodeRef::Global(GlobalTarget::ThenTwins) => Ok(RefClass::ThenTwins),
            CodeRef::Global(GlobalTarget::FrameDesc(_)) => Ok(RefClass::FrameDesc),
            CodeRef::Global(GlobalTarget::BakedRegex(_) | GlobalTarget::RegexImage(_)) => {
                Ok(RefClass::BakedRegex)
            }
            CodeRef::Global(GlobalTarget::Runtime(_)) | CodeRef::Helper(_) => self.runtime(
                runtime_name(target).expect("matched runtime reference"),
                false,
            ),
        }
    }

    fn runtime(&self, name: &str, call: bool) -> Result<RefClass, String> {
        if call && SYNTHESIZED.contains(&name) {
            return Ok(RefClass::Synthesized);
        }
        if self.in_runtime(name) {
            return Ok(if call {
                RefClass::RuntimeCall
            } else {
                RefClass::RuntimeStatic
            });
        }
        if self.in_overlay(name) {
            return Ok(RefClass::Overlay);
        }
        Err(name.to_string())
    }

    /// Whether the runtime defines `name`, under the spelling of either
    /// symbol convention.
    fn in_runtime(&self, name: &str) -> bool {
        defines(&self.image, name)
    }

    /// Whether an overlay defines `name`, which the default image lacks.
    fn in_overlay(&self, name: &str) -> bool {
        self.overlays.iter().any(|ix| defines(ix, name))
    }
}

/// The undecorated name of a runtime reference created by SSA or codegen.
pub(crate) fn runtime_name(target: &CodeRef) -> Option<&'static str> {
    let name = match target {
        CodeRef::Global(GlobalTarget::Runtime(slot)) => slot.macho_name(),
        CodeRef::Helper(helper) => helper.macho_name(),
        _ => return None,
    };
    Some(
        name.strip_prefix('_')
            .expect("runtime reference uses Mach-O spelling"),
    )
}

/// Whether `image` defines `name`, under the spelling of either symbol
/// convention.
fn defines(image: &Image, name: &str) -> bool {
    image.find_symbol(name).is_some() || image.find_symbol(&format!("_{name}")).is_some()
}

/// The functions a program's link writes for it rather than takes
/// from the runtime: the object allocator hooks, bound to the
/// program's own class table.
const SYNTHESIZED: [&str; 2] = ["__torajs_obj_alloc", "__torajs_obj_drop_sized"];

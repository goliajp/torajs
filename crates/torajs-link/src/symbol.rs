//! The names of a link's one namespace. A name is made only here, by one
//! of four entries: [`program_symbol`] (a program's own definition, or
//! [`program_function`] for a function whose name is already owned),
//! [`c_symbol`] (a reference to a C name, or [`c_symbol_static`] for one
//! fixed when tr is compiled), [`stand_in`] (a program definition that
//! takes a runtime C name, only from [`StandIn::ALL`]), and
//! [`image_symbol`] (a name read out of the runtime image).

use crate::format::ObjectFormat;
use spelling::{Spelling, numbered, numbered_pair, prefixed};
use torajs_core::ssa::{DataId, Function};
use torajs_unit::{FunctionRow, ProgramName as UnitProgramName};

/// A name in a link's one namespace, spelled for the format.
#[derive(Clone)]
pub struct Symbol {
    spelling: Spelling,
    made: Made,
}

mod spelling;
pub use spelling::MachoName;

/// Which entry made a symbol; kept beside the text, never read back from it.
/// A [`Definition`] is never `C`; a reference is never `StandIn` or `Entry`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Made {
    Program(ProgramKind),
    C,
    /// [`stand_in`]: a program definition taking a runtime C name
    StandIn,
    /// [`entry`]: the executable entry
    Entry,
    Image,
}

/// `ProgramName` without the borrowed name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProgramKind {
    Fn { local: bool },
    Data,
    Vtable,
    FrameDesc(u32),
    Declared(u32),
    TwinReject,
    ThenTwins,
    TopLevel,
    FnAddr(u32),
    BoxedEntry(u32),
    StrLit(u32),
    StrDyn(u32),
    RegexImage(u32),
    BakedRegex(u32),
    BakedRegexStates(u32),
    ClassNameStr(u32),
}

impl Symbol {
    #[inline]
    pub fn spelled(&self) -> &str {
        self.spelling.text()
    }
    pub fn made(&self) -> Made {
        self.made
    }
    /// The spelling, borrowed when it was fixed when tr was compiled.
    pub(crate) fn into_spelled(self) -> std::borrow::Cow<'static, str> {
        match self.spelling {
            Spelling::Static(text) => text.into(),
            Spelling::Owned(text) => String::from(text).into(),
        }
    }
    /// Whether this names the C name `c_name` as `F` spells it:
    /// `*self == c_symbol::<F>(c_name)` without making the symbol.
    pub fn is_c<F: ObjectFormat>(&self, c_name: &str) -> bool {
        self.spelled().strip_prefix(F::SYMBOL_PREFIX) == Some(c_name)
    }
}

// equality, order and hash read the spelling alone, the same as `str`'s,
// so a table keyed by symbols answers a lookup by text
impl PartialEq for Symbol {
    fn eq(&self, o: &Self) -> bool {
        self.spelled() == o.spelled()
    }
}
impl Eq for Symbol {}
impl PartialOrd for Symbol {
    fn partial_cmp(&self, o: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Symbol {
    fn cmp(&self, o: &Self) -> core::cmp::Ordering {
        self.spelled().cmp(o.spelled())
    }
}
impl core::hash::Hash for Symbol {
    fn hash<H: core::hash::Hasher>(&self, h: &mut H) {
        self.spelled().hash(h)
    }
}
impl core::borrow::Borrow<str> for Symbol {
    fn borrow(&self) -> &str {
        self.spelled()
    }
}
impl core::fmt::Debug for Symbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(self.spelled(), f)
    }
}

impl core::fmt::Display for Symbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.spelled())
    }
}

/// A name the compiler's side of a link defines.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Definition {
    sym: Symbol,
    // kept for byte equality with the old prefix test; removed by the next commit
    legacy_runtime_prefix: bool,
}

impl Definition {
    pub fn symbol(&self) -> &Symbol {
        &self.sym
    }
    pub fn into_symbol(self) -> Symbol {
        self.sym
    }
    pub(crate) fn placeholder(name: ImageName<'_>) -> Self {
        Self {
            sym: image_symbol(name),
            legacy_runtime_prefix: false,
        }
    }

    pub fn spelled(&self) -> &str {
        self.sym.spelled()
    }

    /// Stripped Mach-O omits stand-ins, local functions, and, for now,
    /// program functions whose names carry the runtime prefix.
    pub fn stripped_build_drops_row(&self) -> bool {
        match self.sym.made {
            Made::StandIn => true,
            Made::Program(ProgramKind::Fn { local }) => local || self.legacy_runtime_prefix,
            _ => false,
        }
    }

    /// The bit the old prefix test read (diagnosis count only).
    pub fn legacy_runtime_prefix(&self) -> bool {
        self.legacy_runtime_prefix
    }
}

/// A test's explicit reference spelling.
#[cfg(any(test, feature = "test-support"))]
pub fn test_symbol(text: &str) -> Symbol {
    Symbol {
        spelling: Spelling::Owned(text.into()),
        made: Made::C,
    }
}

/// A test's program-function spelling.
#[cfg(any(test, feature = "test-support"))]
pub fn test_function(name: &str) -> Definition {
    program_symbol(ProgramName::Fn {
        name: SsaName(name),
        local: name.starts_with(".L"),
    })
}

#[cfg(test)]
pub fn compile_test_function(func: &torajs_core::ssa::Function) -> lt::CompiledFunction {
    torajs_codegen::isa::Arm64::compile_function(func)
        .map_name(|_| {
            program_symbol(ProgramName::Fn {
                name: SsaName::function(func),
                local: func.local,
            })
        })
        .map_symbols(|name| test_symbol(&name))
}

#[cfg(any(test, feature = "test-support"))]
pub fn write_test_object(funcs: &[lt::CompiledFunction]) -> Vec<u8> {
    torajs_obj::write_object_with_names(funcs, |i| funcs[i].name.spelled(), Symbol::spelled)
}

impl core::fmt::Display for Definition {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.spelled())
    }
}

/// A spelling taken from a program definition rather than a relocation.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SsaName<'a>(&'a str);

impl<'a> SsaName<'a> {
    pub fn function(func: &'a Function) -> Self {
        Self(&func.name)
    }

    pub fn unit_function(row: FunctionRow<'a>) -> Self {
        Self(row.symbol)
    }
}

/// Spell a reference to data global `data` of the program's module:
/// the spelling of its definition, [`ProgramName::Data`].
pub fn program_data_reference(data: DataId) -> Symbol {
    Symbol {
        spelling: Spelling::Owned(numbered(DataId::LINK_PREFIX, data.0)),
        made: Made::Program(ProgramKind::Data),
    }
}

/// Spell a reference from a decoded unit relocation without making a definition.
pub fn unit_program_reference<F: ObjectFormat>(target: UnitProgramName<&str>) -> Symbol {
    let (kind, spelling) = match target {
        UnitProgramName::Named(name) => (ProgramKind::Fn { local: false }, name.into()),
        UnitProgramName::Vtable(class) => (ProgramKind::Vtable, prefixed("__vtable_", class)),
        UnitProgramName::VdDecl(name) | UnitProgramName::LinkedUnit(name) => (
            ProgramKind::Fn { local: false },
            prefixed(F::SYMBOL_PREFIX, name),
        ),
    };
    Symbol {
        spelling: Spelling::Owned(spelling),
        made: Made::Program(kind),
    }
}

/// What a program symbol names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProgramName<'a> {
    /// a function of the module, by its SSA name; `local` is the
    /// function's own mark that a stripped build gives it no row
    Fn {
        name: SsaName<'a>,
        local: bool,
    },
    /// data global `i` of the program's module: two of one name are
    /// two symbols
    Data(u32),
    /// data row `row` of the `unit`th unit this link places
    UnitData {
        unit: u32,
        row: u32,
    },
    Vtable(&'a str),
    FrameDesc(u32),
    Declared {
        fid: u32,
        c_name: &'a str,
    },
    TwinReject,
    ThenTwins,
    /// the top-level body
    TopLevel,
    FnAddr(u32),
    BoxedEntry(u32),
    StrLit(u32),
    StrDyn(u32),
    RegexImage(u32),
    BakedRegex(u32),
    BakedRegexStates(u32),
    /// the raw-bytes name of class tag `t`
    ClassNameStr(u32),
}

mod stand_in;
pub use stand_in::StandIn;

/// A name read out of the runtime image: borrowed, made only by the
/// modules that read the image.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImageName<'i>(&'i str);

impl<'i> ImageName<'i> {
    pub(crate) fn text(self) -> &'i str {
        self.0
    }
}

impl<'i> ImageName<'i> {
    pub(crate) fn read(name: &'i str) -> ImageName<'i> {
        ImageName(name)
    }
}

/// Entry one: a definition of the program's own, today's spelling.
pub fn program_symbol(name: ProgramName<'_>) -> Definition {
    let kind = match name {
        ProgramName::Fn { local, .. } => ProgramKind::Fn { local },
        ProgramName::Data(_) | ProgramName::UnitData { .. } => ProgramKind::Data,
        ProgramName::Vtable(_) => ProgramKind::Vtable,
        ProgramName::FrameDesc(id) => ProgramKind::FrameDesc(id),
        ProgramName::Declared { fid, .. } => ProgramKind::Declared(fid),
        ProgramName::TwinReject => ProgramKind::TwinReject,
        ProgramName::ThenTwins => ProgramKind::ThenTwins,
        ProgramName::TopLevel => ProgramKind::TopLevel,
        ProgramName::FnAddr(i) => ProgramKind::FnAddr(i),
        ProgramName::BoxedEntry(i) => ProgramKind::BoxedEntry(i),
        ProgramName::StrLit(i) => ProgramKind::StrLit(i),
        ProgramName::StrDyn(i) => ProgramKind::StrDyn(i),
        ProgramName::RegexImage(i) => ProgramKind::RegexImage(i),
        ProgramName::BakedRegex(i) => ProgramKind::BakedRegex(i),
        ProgramName::BakedRegexStates(i) => ProgramKind::BakedRegexStates(i),
        ProgramName::ClassNameStr(t) => ProgramKind::ClassNameStr(t),
    };
    let spelling = match name {
        ProgramName::Fn { name, .. } => Spelling::Owned(name.0.into()),
        ProgramName::Data(i) => Spelling::Owned(numbered(DataId::LINK_PREFIX, i)),
        ProgramName::UnitData { unit, row } => {
            Spelling::Owned(numbered_pair("%%udata.", unit, row))
        }
        ProgramName::Declared { c_name, .. } => Spelling::Owned(c_name.into()),
        ProgramName::Vtable(class) => Spelling::Owned(prefixed("__vtable_", class)),
        ProgramName::FrameDesc(id) => Spelling::Owned(numbered("__frame_desc_", id)),
        ProgramName::TwinReject => Spelling::Static("__torajs.twin_stripped"),
        ProgramName::ThenTwins => Spelling::Static("__torajs_then_twins"),
        ProgramName::TopLevel => Spelling::Static("_main_user"),
        ProgramName::FnAddr(i) => Spelling::Owned(numbered("__torajs_fn_", i)),
        ProgramName::BoxedEntry(i) => Spelling::Owned(numbered("__torajs_boxed_", i)),
        ProgramName::StrLit(i) => Spelling::Owned(numbered("__torajs_str_lit_", i)),
        ProgramName::StrDyn(i) => Spelling::Owned(numbered("__torajs_str_dyn_", i)),
        ProgramName::RegexImage(i) => Spelling::Owned(numbered("__torajs_regex_image_", i)),
        ProgramName::BakedRegex(i) => Spelling::Owned(numbered("___torajs_baked_regex_", i)),
        ProgramName::BakedRegexStates(i) => {
            Spelling::Owned(numbered("___torajs_baked_regex_states_", i))
        }
        ProgramName::ClassNameStr(t) => Spelling::Owned(numbered("__torajs_class_name_str_", t)),
    };
    program_definition(spelling, kind)
}

/// Entry one for a function whose spelling the code generator already
/// owns: the same definition as [`ProgramName::Fn`], without a copy.
pub fn program_function(name: String, local: bool) -> Definition {
    program_definition(
        Spelling::Owned(name.into_boxed_str()),
        ProgramKind::Fn { local },
    )
}

fn program_definition(spelling: Spelling, kind: ProgramKind) -> Definition {
    let legacy_runtime_prefix =
        matches!(kind, ProgramKind::Fn { .. }) && spelling.text().starts_with("___torajs_");
    Definition {
        sym: Symbol {
            spelling,
            made: Made::Program(kind),
        },
        legacy_runtime_prefix,
    }
}

/// Entry two: a reference to the C name `c_name`, as `F` spells it.
pub fn c_symbol<F: ObjectFormat>(c_name: &str) -> Symbol {
    Symbol {
        spelling: Spelling::Owned(prefixed(F::SYMBOL_PREFIX, c_name)),
        made: Made::C,
    }
}

/// Entry two for a C name fixed when tr is compiled: the same symbol as
/// `c_symbol::<F>(macho.c_name())`, borrowing the spelling.
pub fn c_symbol_static<F: ObjectFormat>(macho: MachoName) -> Symbol {
    Symbol {
        spelling: macho.spelling::<F>(),
        made: Made::C,
    }
}

/// Entry three: a program definition standing in for a runtime one.
pub fn stand_in<F: ObjectFormat>(which: StandIn) -> Definition {
    Definition {
        sym: Symbol {
            spelling: MachoName::from(which).spelling::<F>(),
            made: Made::StandIn,
        },
        legacy_runtime_prefix: false,
    }
}

/// The executable entry for this format.
pub fn entry<F: ObjectFormat>() -> Definition {
    Definition {
        sym: Symbol {
            spelling: Spelling::Static(F::ENTRY_SYMBOL),
            made: Made::Entry,
        },
        legacy_runtime_prefix: false,
    }
}

mod linker_own;
pub use linker_own::LinkerOwn;

#[derive(Clone, Copy)]
pub(crate) enum RowName<'a> {
    Ours(&'a Symbol),
    Member(ImageName<'a>),
    Linker(LinkerOwn),
}

impl<'a> RowName<'a> {
    pub(crate) fn spelled(self) -> &'a str {
        match self {
            Self::Ours(symbol) => symbol.spelled(),
            Self::Member(name) => name.text(),
            Self::Linker(which) => which.spelled(),
        }
    }
}

pub(crate) fn linker_own_symbol(name: LinkerOwn) -> Symbol {
    Symbol {
        spelling: Spelling::Static(name.spelled()),
        made: Made::C,
    }
}

/// Entry four: a name the runtime image spells.
pub fn image_symbol(name: ImageName<'_>) -> Symbol {
    Symbol {
        spelling: Spelling::Owned(name.0.into()),
        made: Made::Image,
    }
}

/// The code generator's types as the link takes them: definitions name
/// the functions, symbols the reloc targets.
pub mod lt {
    use super::{Definition, Symbol};
    pub type CompiledFunction = torajs_codegen::CompiledFunction<Definition, Symbol>;
    pub type Reloc = torajs_codegen::reloc::Reloc<Symbol>;
    pub type RelocKind = torajs_codegen::reloc::RelocKind<Symbol>;
    pub type CallTarget = torajs_codegen::reloc::CallTarget<Symbol>;
}

#[cfg(test)]
mod spelling_tests;
#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests;

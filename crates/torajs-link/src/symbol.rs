//! The names of a link's one namespace. A name is made only here, by one
//! of four entries: [`program_symbol`] (a program's own definition),
//! [`c_symbol`] (a reference to a C name), [`stand_in`] (a program
//! definition that takes a runtime C name, only from [`StandIn::ALL`]), and
//! [`image_symbol`] (a name read out of the runtime image).

use crate::format::ObjectFormat;
use torajs_core::ssa::{DataGlobal, Function, GlobalTarget};
use torajs_unit::{DataRow, FunctionRow, ProgramName as UnitProgramName};

/// A name in a link's one namespace, spelled for the format.
#[derive(Clone)]
pub struct Symbol {
    text: Box<str>,
    made: Made,
}

/// Which entry made a symbol; kept beside the text, never read back from it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Made {
    Program(ProgramKind),
    C,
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
    pub fn spelled(&self) -> &str {
        &self.text
    }
    pub fn made(&self) -> Made {
        self.made
    }
}

impl PartialEq for Symbol {
    fn eq(&self, o: &Self) -> bool {
        self.text == o.text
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
        self.text.cmp(&o.text)
    }
}
impl core::hash::Hash for Symbol {
    fn hash<H: core::hash::Hasher>(&self, h: &mut H) {
        self.text.hash(h)
    }
}
impl core::fmt::Debug for Symbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Debug::fmt(&self.text, f)
    }
}

impl core::fmt::Display for Symbol {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(&self.text)
    }
}

/// A name the compiler's side of a link defines.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Definition {
    sym: Symbol,
    origin: Origin,
    // kept for byte equality with the old prefix test; removed by the next commit
    legacy_runtime_prefix: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Origin {
    Program,
    StandIn,
    Entry,
    Placeholder,
}

impl Definition {
    pub fn symbol(&self) -> &Symbol {
        &self.sym
    }
    pub fn origin(&self) -> Origin {
        self.origin
    }
    pub(crate) fn placeholder(name: ImageName<'_>) -> Self {
        Self {
            sym: image_symbol(name),
            origin: Origin::Placeholder,
            legacy_runtime_prefix: false,
        }
    }

    pub fn spelled(&self) -> &str {
        self.sym.spelled()
    }

    /// Stripped Mach-O omits stand-ins, local functions, and, for now,
    /// program functions whose names carry the runtime prefix.
    pub fn stripped_build_drops_row(&self) -> bool {
        match (self.origin, self.sym.made) {
            (Origin::StandIn, _) => true,
            (Origin::Program, Made::Program(ProgramKind::Fn { local })) => {
                local || self.legacy_runtime_prefix
            }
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
        text: text.into(),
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

    pub fn data(global: &'a DataGlobal) -> Self {
        Self(&global.name)
    }

    pub fn unit_function(row: FunctionRow<'a>) -> Self {
        Self(row.symbol)
    }

    pub fn unit_data(row: DataRow<'a>) -> Self {
        Self(row.name)
    }
}

/// Spell a reference from an SSA data address. Definitions use [`SsaName`].
pub fn program_data_reference(target: &GlobalTarget) -> Symbol {
    debug_assert!(matches!(
        target,
        GlobalTarget::Data(_) | GlobalTarget::FnCell { .. }
    ));
    Symbol {
        text: target.legacy_name().into_owned().into_boxed_str(),
        made: Made::Program(ProgramKind::Data),
    }
}

/// Spell a reference from a decoded unit relocation without making a definition.
pub fn unit_program_reference<F: ObjectFormat>(target: UnitProgramName<&str>) -> Symbol {
    let (kind, spelling) = match target {
        UnitProgramName::Named(name) => (ProgramKind::Fn { local: false }, name.into()),
        UnitProgramName::Vtable(class) => (ProgramKind::Vtable, format!("__vtable_{class}")),
        UnitProgramName::VdDecl(name) | UnitProgramName::LinkedUnit(name) => (
            ProgramKind::Fn { local: false },
            [F::SYMBOL_PREFIX, name].concat(),
        ),
    };
    Symbol {
        text: spelling.into_boxed_str(),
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
    Data(SsaName<'a>),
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
        ProgramName::Data(_) => ProgramKind::Data,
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
    let s = match name {
        ProgramName::Fn { name, .. } | ProgramName::Data(name) => name.0.to_string(),
        ProgramName::Declared { c_name, .. } => c_name.to_string(),
        ProgramName::Vtable(class) => format!("__vtable_{class}"),
        ProgramName::FrameDesc(id) => format!("__frame_desc_{id}"),
        ProgramName::TwinReject => "__torajs.twin_stripped".to_string(),
        ProgramName::ThenTwins => "__torajs_then_twins".to_string(),
        ProgramName::TopLevel => "_main_user".to_string(),
        ProgramName::FnAddr(i) => format!("__torajs_fn_{i}"),
        ProgramName::BoxedEntry(i) => format!("__torajs_boxed_{i}"),
        ProgramName::StrLit(i) => format!("__torajs_str_lit_{i}"),
        ProgramName::StrDyn(i) => format!("__torajs_str_dyn_{i}"),
        ProgramName::RegexImage(i) => format!("__torajs_regex_image_{i}"),
        ProgramName::BakedRegex(i) => format!("___torajs_baked_regex_{i}"),
        ProgramName::BakedRegexStates(i) => format!("___torajs_baked_regex_states_{i}"),
        ProgramName::ClassNameStr(t) => format!("__torajs_class_name_str_{t}"),
    };
    let legacy_runtime_prefix =
        matches!(kind, ProgramKind::Fn { .. }) && s.starts_with("___torajs_");
    Definition {
        sym: Symbol {
            text: s.into(),
            made: Made::Program(kind),
        },
        origin: Origin::Program,
        legacy_runtime_prefix,
    }
}

/// Entry two: a reference to the C name `c_name`, as `F` spells it.
pub fn c_symbol<F: ObjectFormat>(c_name: &str) -> Symbol {
    Symbol {
        text: [F::SYMBOL_PREFIX, c_name].concat().into(),
        made: Made::C,
    }
}

/// Entry three: a program definition standing in for a runtime one.
pub fn stand_in<F: ObjectFormat>(which: StandIn) -> Definition {
    Definition {
        sym: c_symbol::<F>(which.c_name()),
        origin: Origin::StandIn,
        legacy_runtime_prefix: false,
    }
}

/// The executable entry for this format.
pub fn entry<F: ObjectFormat>() -> Definition {
    Definition {
        sym: Symbol {
            text: F::ENTRY_SYMBOL.into(),
            made: Made::C,
        },
        origin: Origin::Entry,
        legacy_runtime_prefix: false,
    }
}

/// Symbols the executable writer itself supplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkerOwn {
    ElfStart,
    ElfAuxv,
    CoffText,
    CoffBss,
    CoffRdata,
    CoffXdata,
    CoffChkstk,
    CoffInitBegin,
    CoffInitEnd,
    CoffCtorBegin,
    CoffCtorEnd,
    CoffTlsCallbacksBegin,
    CoffTlsCallbacksEnd,
    CoffTlsEnd,
    CoffFloatUsed,
    CoffAtexitFunctions,
    CoffAtexitCount,
    CoffMainCrtStartup,
    CoffFloor,
    CoffImportGetEnvironmentStringsW,
    CoffImportWideCharToMultiByte,
    CoffStrlen,
    CoffStrncmp,
    CoffExit,
    CoffImportGetProcessHeap,
    CoffImportWriteFile,
    CoffImportGetCommandLineW,
    CoffImportGetStdHandle,
    CoffAtexit,
    CoffWrite,
    CoffRound,
    CoffTrunc,
    CoffImportExitProcess,
    CoffImportHeapAlloc,
    CoffCeil,
}

impl LinkerOwn {
    pub(crate) const fn spelled(self) -> &'static str {
        match self {
            Self::ElfStart => "_start",
            Self::ElfAuxv => "__torajs_auxv",
            Self::CoffText => ".text",
            Self::CoffBss => ".bss",
            Self::CoffRdata => ".rdata",
            Self::CoffXdata => ".xdata",
            Self::CoffChkstk => "__chkstk",
            Self::CoffInitBegin => "__xi_a",
            Self::CoffInitEnd => "__xi_z",
            Self::CoffCtorBegin => "__xc_a",
            Self::CoffCtorEnd => "__xc_z",
            Self::CoffTlsCallbacksBegin => "__xl_a",
            Self::CoffTlsCallbacksEnd => "__xl_z",
            Self::CoffTlsEnd => "_tls_end",
            Self::CoffFloatUsed => "_fltused",
            Self::CoffAtexitFunctions => "__torajs_atexit_fns",
            Self::CoffAtexitCount => "__torajs_atexit_count",
            Self::CoffMainCrtStartup => "mainCRTStartup",
            Self::CoffFloor => "floor",
            Self::CoffImportGetEnvironmentStringsW => "__imp_GetEnvironmentStringsW",
            Self::CoffImportWideCharToMultiByte => "__imp_WideCharToMultiByte",
            Self::CoffStrlen => "strlen",
            Self::CoffStrncmp => "strncmp",
            Self::CoffExit => "exit",
            Self::CoffImportGetProcessHeap => "__imp_GetProcessHeap",
            Self::CoffImportWriteFile => "__imp_WriteFile",
            Self::CoffImportGetCommandLineW => "__imp_GetCommandLineW",
            Self::CoffImportGetStdHandle => "__imp_GetStdHandle",
            Self::CoffAtexit => "atexit",
            Self::CoffWrite => "write",
            Self::CoffRound => "round",
            Self::CoffTrunc => "trunc",
            Self::CoffImportExitProcess => "__imp_ExitProcess",
            Self::CoffImportHeapAlloc => "__imp_HeapAlloc",
            Self::CoffCeil => "ceil",
        }
    }
}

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
        text: name.spelled().into(),
        made: Made::C,
    }
}

/// Entry four: a name the runtime image spells.
pub fn image_symbol(name: ImageName<'_>) -> Symbol {
    Symbol {
        text: name.0.into(),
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

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests;

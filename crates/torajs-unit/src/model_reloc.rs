//! The owned relocation types: a function's relocations and the
//! targets a relocation resolves to.

use alloc::string::String;

/// One relocation in a function's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reloc {
    /// Byte offset into the function's code.
    pub offset: u32,
    pub kind: RelocKind,
    pub target: RelocTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelocKind {
    CallSite,
    Page21,
    PageOff12,
    Pc32,
    AbsPtr64,
}

/// A program symbol a unit references by name and source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProgramName<N> {
    /// A program definition by its SSA name.
    Named(N),
    /// A dispatch table by its class name.
    Vtable(N),
    /// A virtual-dispatch declaration by its SSA name.
    VdDecl(N),
    /// A definition supplied by a dependency unit, by its SSA name.
    LinkedUnit(N),
}

impl<N> ProgramName<N> {
    pub(crate) fn map<U>(self, f: impl FnOnce(N) -> U) -> ProgramName<U> {
        match self {
            Self::Named(name) => ProgramName::Named(f(name)),
            Self::Vtable(class) => ProgramName::Vtable(f(class)),
            Self::VdDecl(name) => ProgramName::VdDecl(f(name)),
            Self::LinkedUnit(name) => ProgramName::LinkedUnit(f(name)),
        }
    }
}

/// What a relocation resolves to: an index in this unit or an
/// external symbol named by its source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelocTarget {
    /// Index into `functions`: the function's entry.
    Func(u32),
    /// Index into `functions`: its boxed entry.
    BoxedEntry(u32),
    /// Index into `strings`: the static string cell.
    StaticStr(u32),
    /// Index into `strings`: the heap string cell.
    DynStr(u32),
    /// Index into `data`.
    Data(u32),
    /// A runtime symbol by its C name, before object-format decoration.
    Runtime(String),
    Program(ProgramName<String>),
}

//! The owned form of a unit: what a builder fills in and
//! [`Unit::write`](crate::Unit::write) lays out. Every cross-reference
//! is an index into one of the unit's own lists.

use alloc::string::String;
use alloc::vec::Vec;
use core::ops::Range;

/// The instruction set a unit's machine code is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Isa {
    Aarch64,
    X86_64,
    Wasm32,
}

/// The object format a unit's relocations are written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    MachO,
    Elf64,
    Pe,
    WasmComponent,
}

/// One precompiled module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// The module's identity string, `builtin:events` for `node:events`.
    pub name: String,
    pub isa: Isa,
    pub format: Format,
    /// A digest of the target facts the code was compiled under, opaque
    /// here; a reader compares it with its own.
    pub target_facts: Vec<u8>,
    /// The hash of the unit's source.
    pub source_hash: [u8; 32],
    /// The class tags the unit owns, empty for a unit that owns none;
    /// every class and anonymous layout tag lies inside.
    pub tags: Range<u32>,
    /// The units this one calls into, by name.
    pub deps: Vec<String>,
    /// The function that runs the module's top level, index into
    /// `functions`.
    pub init: u32,
    pub exports: Vec<Export>,
    /// Type annotations, as source text; signatures and fields name
    /// them by index.
    pub types: Vec<String>,
    pub signatures: Vec<Signature>,
    pub classes: Vec<Class>,
    pub methods: Vec<Method>,
    pub anon_layouts: Vec<AnonLayout>,
    pub data: Vec<DataGlobal>,
    /// Addresses inside the data globals' initial bytes.
    pub data_relocs: Vec<DataReloc>,
    pub strings: Vec<LitString>,
    pub fn_names: Vec<FnName>,
    pub functions: Vec<Function>,
    pub scan_facts: Vec<ScanFact>,
}

/// One name the module exports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Export {
    /// `default` for the default export.
    pub name: String,
    pub target: ExportTarget,
}

/// What an export names, by index into the unit's list of that kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportTarget {
    Function(u32),
    Class(u32),
    Data(u32),
    Type(u32),
}

/// The typed signature of one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    /// Index into `functions`.
    pub func: u32,
    /// Indices into `types`: each parameter's annotation as declared.
    pub params: Vec<u32>,
    /// Index into `types`: the declared result annotation.
    pub ret: u32,
    /// How the frame returns its result, opaque here.
    pub result_repr: u32,
    /// The parameters' SSA types, as the compiler spells them; indices
    /// into `types`, one per parameter of the compiled function.
    pub ssa_params: Vec<u32>,
    /// The SSA return type's spelling, index into `types`.
    pub ssa_ret: u32,
}

/// One class layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Class {
    pub name: String,
    /// Index into `classes`.
    pub parent: Option<u32>,
    pub tag: u32,
    /// Index into `functions`.
    pub ctor: Option<u32>,
    /// The function that releases an instance's fields, index into
    /// `functions`.
    pub drop: Option<u32>,
    /// In layout order.
    pub fields: Vec<Field>,
    /// A declared class; false for an anonymous object layout.
    pub is_named: bool,
    /// A generic class's specialization: the row wears the class's
    /// identity under a tag of its own.
    pub is_generic: bool,
    /// The part of `name` the class prints as, `(offset, len)` in
    /// bytes; `None` prints the whole name.
    pub shown: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub offset: u32,
    /// Index into `types`; `None` when the source writes no type for
    /// it (a class the compiler declares itself).
    pub ty: Option<u32>,
    /// The runtime's coarse discriminator of the field's type.
    pub type_tag: u8,
}

/// One method row: a class member implemented by a function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Method {
    /// Index into `classes`.
    pub class: u32,
    pub name: String,
    /// Index into `functions`.
    pub func: u32,
    pub kind: MethodKind,
    pub is_static: bool,
    /// The boxed adapter a runtime dispatch calls, index into
    /// `functions`.
    pub adapter: u32,
    /// The receiver-polymorphic twin's adapter, index into `functions`.
    pub twin: Option<u32>,
    pub flags: MethodFlags,
}

/// What the runtime reads off a method row besides its functions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MethodFlags {
    /// The body never reads its receiver.
    pub this_free: bool,
    /// `adapter` is itself the receiver-polymorphic twin.
    pub twin_primary: bool,
    /// The class declares the method rather than inherits it.
    pub declared_here: bool,
    /// The body reaches a private element.
    pub touches_private: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodKind {
    Method,
    Getter,
    Setter,
}

/// An anonymous object layout and the tag the unit gave it; `shape`
/// is the layout's key text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnonLayout {
    pub shape: String,
    pub tag: u32,
}

/// A data global the unit defines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataGlobal {
    pub name: String,
    pub size: u32,
    pub align: u32,
    /// The initial bytes, at most `size` of them; the rest is zero.
    pub init: Vec<u8>,
    /// The global's type, index into `types`.
    pub ty: Option<u32>,
}

/// An address the linker writes into a data global's initial bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataReloc {
    /// Index into `data`.
    pub data: u32,
    /// Byte offset into the global's `init`.
    pub offset: u32,
    /// Always [`RelocKind::AbsPtr64`] in this version.
    pub kind: RelocKind,
    pub target: RelocTarget,
}

/// A literal string the code addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LitString {
    pub bytes: Vec<u8>,
    pub is_latin1: bool,
    /// The string's `length`, in UTF-16 code units: the byte count
    /// when `is_latin1`, half of it otherwise.
    pub length: u32,
}

/// The `.name` a function shows, its `.length` and its `toString` text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnName {
    /// Index into `functions`.
    pub func: u32,
    pub name: String,
    /// ECMA-262 `Function.length`.
    pub arity: u32,
    /// Index into `strings`; `None` for a function the compiler writes.
    pub source: Option<u32>,
}

/// One compiled function. A unit's functions carry no export flag:
/// a user program reaches one only through `exports`, a class row or
/// a method row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub symbol: String,
    pub code: Vec<u8>,
    pub frame: Frame,
    /// Code offset ranges of the function's loops.
    pub loops: Vec<Loop>,
    pub relocs: Vec<Reloc>,
}

/// A function's frame layout, field for field as codegen records it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    pub alloca_bytes: u32,
    pub callee_saved_gpr_mask: u32,
    pub callee_saved_fpr_mask: u32,
    pub fpr_save_bytes: u32,
    pub uses_calls: bool,
    /// The register number the prologue zeroes.
    pub zeroed: Option<u32>,
    pub in_slots: u32,
    pub pops: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Loop {
    pub start: u32,
    pub end: u32,
}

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

/// One fact the unit contributes to a whole-program scan, keyed by the
/// scan's name; the payload is the scan's own encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanFact {
    pub name: String,
    pub data: Vec<u8>,
}

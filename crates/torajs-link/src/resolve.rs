//! Reloc resolver — walks per-function reloc tables, resolves
//! every target symbol to its final virtual address via the link
//! context's `SymTable`, and patches the affected instruction
//! word (or 8-byte data slot) in place against a mutable copy of
//! the function bytes.
//!
//! Inputs:
//! - `funcs: &[CompiledFunction]` — codegen output (bytes + relocs +
//!   name). The convention `FuncId(i) == funcs[i]` mirrors
//!   `torajs_core::ssa::Module::funcs`.
//! - `fn_vaddrs: &[u64]` — pre-computed final virtual address for
//!   each function (one entry per `funcs[i]`, same indexing). This
//!   comes from the layout pass (S3); for unit tests it's an
//!   arbitrary `u64` that mocks the post-layout vaddr.
//! - `sym_table: &SymTable` — external symbol name → vaddr map,
//!   for `CallTarget::Extern` and `Page21/PageOff12/Pc32/AbsPtr64`
//!   target_sym that don't resolve to a defined function in
//!   `funcs`. Future: the staticlib (`.a`) symbol-extraction pass
//!   (S7) feeds this map; for now callers supply it directly.
//!
//! Output: one `ResolvedFunction` per input function, with `bytes`
//! cloned and patched in place. The driver's next stage (S3 layout)
//! concatenates `bytes` into the final `__TEXT` payload at
//! `vaddr` offsets that already match the displacements baked in
//! here.

use std::collections::BTreeMap;

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind};
use torajs_codegen::id_hash::HashMap as IdHashMap;

use crate::fn_addr_syms::fn_addr_alias_index;
use crate::isa_arm64::patch_reloc_site;
use crate::isa_ops::IsaOps;

/// External-symbol resolution map: name → final virtual address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SymTable(BTreeMap<crate::symbol::Symbol, (u64, By)>);

impl SymTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn define(&mut self, definition: Defined<'_>, address: u64) {
        let (_, source) = definition.name_and_source();
        self.0.insert(definition.owned_name(), (address, source));
    }

    /// [`Self::define`] of a definition the caller is done with: its
    /// symbol moves into the table instead of being copied.
    pub fn define_owned(&mut self, definition: crate::symbol::Definition, address: u64) {
        let source = by_made(definition.symbol().made());
        self.0.insert(definition.into_symbol(), (address, source));
    }

    pub(crate) fn define_first(&mut self, definition: Defined<'_>, address: u64) {
        let (_, source) = definition.name_and_source();
        self.0
            .entry(definition.owned_name())
            .or_insert((address, source));
    }

    pub fn get(&self, name: &crate::symbol::Symbol) -> Option<&u64> {
        self.0.get(name).map(|(address, _)| address)
    }

    pub fn keys(&self) -> impl Iterator<Item = &crate::symbol::Symbol> {
        self.0.keys()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&crate::symbol::Symbol, &u64)> {
        self.0.iter().map(|(name, (address, _))| (name, address))
    }

    pub(crate) fn definitions(&self) -> impl Iterator<Item = (&crate::symbol::Symbol, u64, By)> {
        self.0
            .iter()
            .map(|(name, &(address, source))| (name, address, source))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_define(&mut self, text: &str, address: u64) {
        self.define(
            Defined::Member(crate::symbol::ImageName::read(text)),
            address,
        );
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_addresses<'a>(pairs: impl IntoIterator<Item = (&'a str, u64)>) -> Self {
        let mut table = Self::new();
        for (name, address) in pairs {
            table.test_define(name, address);
        }
        table
    }

    pub fn contains_key(&self, name: &crate::symbol::Symbol) -> bool {
        self.0.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn merge(&mut self, other: Self) {
        self.0.extend(other.0);
    }

    pub(crate) fn subtract_base(mut self, base: u64) -> Self {
        for (address, _) in self.0.values_mut() {
            *address -= base;
        }
        self
    }

    pub(crate) fn retain(
        &mut self,
        mut keep: impl FnMut(&crate::symbol::Symbol, &mut u64) -> bool,
    ) {
        self.0.retain(|name, (address, _)| keep(name, address));
    }
}

/// The final symbol table of one link, each name borrowed from where
/// it is defined (a member, a user fn, the link's own tables) instead
/// of copied into an owned key.
pub struct SymIndex<'s> {
    map: IdHashMap<&'s str, (u64, By)>,
}

/// Who defined a name of a [`SymIndex`]; kept beside the address, never read back from the text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum By {
    /// a program definition (`Made::Program`)
    Program,
    /// a stand-in or the entry (`Made::StandIn`, `Made::Entry`), or a name the link spells in C for its own tables
    StandIn,
    /// a runtime member's definition, a dyld stub, a TLV variable
    Member,
    /// a name the caller resolved against an image export (`LinkConfig::sym_table`)
    Image,
}

/// A definition named by its source at the linker boundary.
#[derive(Clone, Copy)]
pub enum Defined<'a> {
    Ours(&'a crate::symbol::Definition),
    Member(crate::symbol::ImageName<'a>),
    Linker(crate::symbol::LinkerOwn),
}

impl<'a> Defined<'a> {
    fn owned_name(self) -> crate::symbol::Symbol {
        match self {
            Defined::Ours(def) => def.symbol().clone(),
            Defined::Member(name) => crate::symbol::image_symbol(name),
            Defined::Linker(name) => crate::symbol::linker_own_symbol(name),
        }
    }

    fn name_and_source(self) -> (&'a str, By) {
        match self {
            Defined::Ours(def) => (def.spelled(), by_made(def.symbol().made())),
            Defined::Member(name) => (name.text(), By::Member),
            Defined::Linker(name) => (name.spelled(), By::StandIn),
        }
    }
}

fn by_made(made: crate::symbol::Made) -> By {
    use crate::symbol::Made;
    match made {
        Made::Program(_) => By::Program,
        Made::StandIn | Made::Entry => By::StandIn,
        Made::Image => By::Image,
        Made::C => unreachable!("a definition is never made by the C-name entry"),
    }
}

/// What a second definition of a name does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dup {
    KeepFirst,
    Replace,
}

impl<'s> SymIndex<'s> {
    pub fn with_capacity(n: usize) -> Self {
        SymIndex {
            map: IdHashMap::with_capacity_and_hasher(n, Default::default()),
        }
    }

    /// the one way in
    pub fn define(&mut self, definition: Defined<'s>, vaddr: u64, dup: Dup) {
        let (name, by) = definition.name_and_source();
        self.record(name, vaddr, by, dup);
    }

    pub(crate) fn add_resolved(&mut self, table: &'s SymTable, source_override: Option<By>) {
        for (name, vaddr, source) in table.definitions() {
            self.record(
                name.spelled(),
                vaddr,
                source_override.unwrap_or(source),
                Dup::Replace,
            );
        }
    }

    fn record(&mut self, name: &'s str, vaddr: u64, by: By, dup: Dup) {
        match dup {
            Dup::KeepFirst => {
                self.map.entry(name).or_insert((vaddr, by));
            }
            Dup::Replace => {
                self.map.insert(name, (vaddr, by));
            }
        }
    }

    /// who defined `name`, for a diagnosis
    pub fn by(&self, name: &str) -> Option<By> {
        self.map.get(name).map(|(_, b)| *b)
    }
}

/// The virtual address of a link symbol or a name read from an image.
pub trait SymLookup {
    fn vaddr(&self, name: &crate::symbol::Symbol) -> Option<u64>;
    fn image_vaddr(&self, name: crate::symbol::ImageName<'_>) -> Option<u64>;
}

impl SymLookup for SymTable {
    fn vaddr(&self, name: &crate::symbol::Symbol) -> Option<u64> {
        self.get(name).copied()
    }

    fn image_vaddr(&self, name: crate::symbol::ImageName<'_>) -> Option<u64> {
        self.0.get(name.text()).map(|(address, _)| *address)
    }
}

impl SymLookup for SymIndex<'_> {
    fn vaddr(&self, name: &crate::symbol::Symbol) -> Option<u64> {
        self.map.get(name.spelled()).map(|(address, _)| *address)
    }

    fn image_vaddr(&self, name: crate::symbol::ImageName<'_>) -> Option<u64> {
        self.map.get(name.text()).map(|(address, _)| *address)
    }
}

/// One function's bytes after every reloc has been resolved and
/// patched against the link context.
#[derive(Debug, Clone)]
pub struct ResolvedFunction {
    pub name: String,
    /// Final virtual address where this function's bytes will sit
    /// in the linked image's `__TEXT,__text`.
    pub vaddr: u64,
    pub bytes: Vec<u8>,
}

/// Walk each function's reloc table and patch the affected
/// instruction / 8-byte slot in place.
///
/// Panics on:
/// - `fn_vaddrs.len() != funcs.len()` (caller bug — layout pass
///   must enumerate every function).
/// - `CallTarget::Func(fid)` with `fid.0 >= funcs.len()` (stale
///   FuncId — codegen emitted a reloc for a function the linker
///   doesn't know about).
/// - `CallSite::Extern` / `Page21` / `PageOff12` / `Pc32` / `AbsPtr64`
///   target_sym not in `sym_table` and not a defined function name
///   (unresolved external — the linker can't fabricate addresses).
/// - A BRANCH26 displacement (addend included) outside `± 128 MiB`,
///   or a PAGE21 target page outside `± 4 GiB` (silent corruption
///   would be strictly worse than a loud panic; surfaces an
///   over-sized `__TEXT` segment as a build-time error).
/// - PAGEOFF12 on a scaled load / store whose target is not aligned to
///   the access size (the immediate would reach the word below it).
/// - A `Pc32`, an x86-64 relocation. Every link entry rejects one up
///   front ([`crate::isa_relocs::check_relocs`]).
pub(crate) fn apply_relocs(
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    sym_table: &dyn SymLookup,
    slots: NamedSlots,
) -> Vec<ResolvedFunction> {
    apply_relocs_with(funcs, fn_vaddrs, sym_table, slots, patch_reloc_site)
}

/// [`apply_relocs`] patching each site with `patch(bytes, byte_offset,
/// fn_vaddr, kind, target_vaddr)`, the instruction set's patcher.
pub(crate) fn apply_relocs_with(
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    sym_table: &dyn SymLookup,
    slots: NamedSlots,
    patch: impl Fn(&mut [u8], u32, u64, &RelocKind, u64),
) -> Vec<ResolvedFunction> {
    assert_eq!(
        funcs.len(),
        fn_vaddrs.len(),
        "fn_vaddrs must have one entry per CompiledFunction (got {} vs {})",
        fn_vaddrs.len(),
        funcs.len()
    );

    let mut out: Vec<ResolvedFunction> = Vec::with_capacity(funcs.len());
    let targets = Targets::new(funcs, fn_vaddrs, sym_table, slots);

    for (i, f) in funcs.iter().enumerate() {
        let mut bytes = f.bytes.clone();
        let fn_vaddr = fn_vaddrs[i];

        for r in &f.relocs {
            let target_vaddr = targets.resolve(&r.kind);
            patch(&mut bytes, r.byte_offset, fn_vaddr, &r.kind, target_vaddr);
        }

        out.push(ResolvedFunction {
            name: f.name.to_string(),
            vaddr: fn_vaddr,
            bytes,
        });
    }

    out
}

/// `isa`'s [`apply_relocs`] under Mach-O, where a named reloc may land
/// on any slot ([`NamedSlots::All`]).
pub(crate) fn apply_macho_relocs(
    isa: &IsaOps,
    funcs: &[CompiledFunction],
    fn_vaddrs: &[u64],
    sym_table: &dyn SymLookup,
) -> Vec<ResolvedFunction> {
    (isa.apply_relocs)(funcs, fn_vaddrs, sym_table, NamedSlots::All)
}

/// Which user fn slots a reloc that names its target can land on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamedSlots {
    /// Every slot, declarations included, the first of each name.
    /// Mach-O spells a runtime definition behind an underscore that a
    /// declaration slot's name lacks, so a reference to the one never
    /// meets the other.
    All,
    /// Only the slots with bytes. Under a format without a symbol
    /// prefix a declaration slot carries the runtime definition's own
    /// name, and a reference to that name must reach the definition.
    Defined,
}

fn symbol_lookup_diag() -> bool {
    std::env::var_os("TORAJS_LINK_LOOKUP_DIAG").is_some()
}

/// Where a reloc's target lands: user fns by `FuncId` or by name,
/// then the fn address aliases, then the sym table.
struct Targets<'a> {
    /// the first fn of each name, the one a front-to-back scan finds
    by_name: IdHashMap<&'a crate::symbol::Symbol, usize>,
    fn_vaddrs: &'a [u64],
    sym_table: &'a dyn SymLookup,
}

impl<'a> Targets<'a> {
    fn new(
        funcs: &'a [CompiledFunction],
        fn_vaddrs: &'a [u64],
        sym_table: &'a dyn SymLookup,
        slots: NamedSlots,
    ) -> Self {
        let mut by_name = IdHashMap::with_capacity_and_hasher(funcs.len(), Default::default());
        for (i, f) in funcs.iter().enumerate() {
            if slots == NamedSlots::All || !f.bytes.is_empty() {
                by_name.entry(f.name.symbol()).or_insert(i);
            }
        }
        Targets {
            by_name,
            fn_vaddrs,
            sym_table,
        }
    }

    fn resolve(&self, kind: &RelocKind) -> u64 {
        match kind {
            RelocKind::CallSite {
                target: CallTarget::Func(fid),
            } => {
                let idx = fid.0 as usize;
                assert!(
                    idx < self.fn_vaddrs.len(),
                    "CallSite::Func references FuncId({}) but only {} functions in input",
                    fid.0,
                    self.fn_vaddrs.len()
                );
                self.fn_vaddrs[idx]
            }
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => self.lookup(name),
            RelocKind::Page21 { target_sym }
            | RelocKind::PageOff12 { target_sym }
            | RelocKind::Pc32 { target_sym }
            | RelocKind::AbsPtr64 { target_sym } => self.lookup(target_sym),
        }
    }

    fn lookup(&self, name: &crate::symbol::Symbol) -> u64 {
        if let Some(&i) = self.by_name.get(name) {
            if symbol_lookup_diag() {
                eprintln!("[link-symbol] by_name hit {name}");
            }
            return self.fn_vaddrs[i];
        }
        // a user fn's address alias resolves straight off the vaddr table,
        // ahead of any same-named entry in `sym_table`
        if let Some(i) = fn_addr_alias_index(name.spelled()).filter(|&i| i < self.fn_vaddrs.len()) {
            return self.fn_vaddrs[i];
        }
        self.sym_table.vaddr(name).unwrap_or_else(|| {
            panic!("unresolved symbol {name:?} (not a defined function, not in sym_table)")
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn resolved_address_and_source_follow_the_same_definition() {
        use crate::format::Pe;
        use crate::symbol::{ImageName, StandIn, stand_in};

        let stand_in = stand_in::<Pe>(StandIn::__torajs_then_twins);
        let ours = Defined::Ours(&stand_in);
        let member = Defined::Member(ImageName::read(stand_in.spelled()));
        let observed = |table: &SymTable| {
            let (_, address, source) = table.definitions().next().unwrap();
            (address, source)
        };

        let mut table = SymTable::new();
        table.define(member, 1);
        table.define_first(ours, 2);
        assert_eq!(observed(&table), (1, By::Member));
        table.define(ours, 2);
        assert_eq!(observed(&table), (2, By::StandIn));

        let mut incoming = SymTable::new();
        incoming.define(member, 3);
        table.merge(incoming);
        assert_eq!(observed(&table), (3, By::Member));
    }

    #[test]
    fn every_definition_entry_maps_to_its_source() {
        use crate::format::MachO;
        use crate::symbol::{
            Definition, ImageName, ProgramName, StandIn, entry, program_symbol, stand_in,
        };

        let source = |def: &Definition| Defined::Ours(def).name_and_source().1;
        assert_eq!(source(&program_symbol(ProgramName::TopLevel)), By::Program);
        assert_eq!(
            source(&stand_in::<MachO>(StandIn::__torajs_then_twins)),
            By::StandIn
        );
        assert_eq!(source(&entry::<MachO>()), By::StandIn);
        assert_eq!(
            source(&Definition::placeholder(ImageName::read("_x"))),
            By::Image
        );
    }

    use super::*;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_core::ssa::{
        BinOp, Block, BlockId, CallTarget as SsaCallTarget, FuncId, Function, Inst, InstKind,
        Operand, Terminator, Type, ValueId, ValueInfo,
    };

    /// `fn _foo() -> i64 { 7 + 0 }` — same shape as the
    /// torajs-obj S5-b multi-fn fixture; compiles to 16 bytes.
    fn build_foo_returns_7() -> Function {
        let v0 = ValueId(0);
        Function {
            name: "_foo".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![Inst {
                    result: Some(v0),
                    kind: InstKind::BinOp(BinOp::Add, Operand::ConstI64(7), Operand::ConstI64(0)),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    /// `fn _caller() -> i64 { _foo() }` calling `FuncId(0)` (i.e.
    /// the callee at `funcs[0]`). 20 bytes, one BL reloc at
    /// byte_offset 8.
    fn build_caller_calls_foo(callee: FuncId) -> Function {
        let v0 = ValueId(0);
        Function {
            name: "_caller".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![Inst {
                    result: Some(v0),
                    kind: InstKind::Call(SsaCallTarget::post_settle(callee), Vec::new()),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        }
    }

    /// Headline acceptance — `_caller` calling `_foo`. Place
    /// `_foo` at 0x100000 and `_caller` at 0x100020 (32 byte gap).
    /// The BL site at `_caller + 8 = 0x100028` must encode a
    /// displacement of `0x100000 - 0x100028 = -0x28 = -40 B`.
    /// imm26 = -40 / 4 = -10 = 0x03FF_FFF6 in 26-bit two's
    /// complement. BL opcode 0x94000000 patched → 0x97FFFFF6.
    #[test]
    fn apply_relocs_patches_bl_displacement_in_place() {
        let foo = crate::symbol::compile_test_function(&build_foo_returns_7());
        let caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));

        // Confirm pre-patch state: BL site at caller[8..12] is
        // the unpatched 0x94000000 instruction word.
        assert_eq!(caller.relocs.len(), 1);
        assert_eq!(caller.relocs[0].byte_offset, 8);
        let pre_bl = u32::from_le_bytes(caller.bytes[8..12].try_into().unwrap());
        assert_eq!(pre_bl, 0x9400_0000, "pre-patch BL = bare opcode");

        let fn_vaddrs = vec![0x0000_0000_0010_0000, 0x0000_0000_0010_0020];
        let sym = SymTable::new();
        let out = apply_relocs(
            &[foo.clone(), caller.clone()],
            &fn_vaddrs,
            &sym,
            NamedSlots::All,
        );

        // _foo unchanged (no relocs).
        assert_eq!(out[0].bytes, foo.bytes);
        assert_eq!(out[0].vaddr, 0x100000);
        assert_eq!(out[0].name, "_foo");

        // _caller BL site patched.
        let post_bl = u32::from_le_bytes(out[1].bytes[8..12].try_into().unwrap());
        // Expected imm26 = -10 = 0x03FFFFF6.
        // patched = 0x94000000 | 0x03FFFFF6 = 0x97FFFFF6.
        assert_eq!(post_bl, 0x97FF_FFF6);
        assert_eq!(post_bl & 0x03FF_FFFF, 0x03FF_FFF6);
    }

    /// External symbol resolution — `_caller` calling extern
    /// `_libm_fmod` (codegen would emit this for FRem). The link
    /// driver looks up `_libm_fmod` in `sym_table`, computes the
    /// displacement, and patches in place.
    #[test]
    fn apply_relocs_resolves_extern_call() {
        let mut caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));
        // Replace the FuncId reloc with an Extern one targeting
        // _libm_fmod.
        caller.relocs.clear();
        caller.relocs.push(Reloc {
            byte_offset: 8,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol("_libm_fmod")),
            },
        });

        let fn_vaddrs = vec![0x100020];
        let mut sym = SymTable::new();
        sym.test_define("_libm_fmod", 0x100040);

        let out = apply_relocs(
            std::slice::from_ref(&caller),
            &fn_vaddrs,
            &sym,
            NamedSlots::All,
        );

        // Site = 0x100020 + 8 = 0x100028; target = 0x100040.
        // Displacement = 0x100040 - 0x100028 = +24 B → imm26 = 6.
        let post_bl = u32::from_le_bytes(out[0].bytes[8..12].try_into().unwrap());
        assert_eq!(post_bl & 0x03FF_FFFF, 6, "extern call displacement / 4 = 6");
        assert_eq!(post_bl, 0x9400_0006);
    }

    /// Page21 + PageOff12 pair resolution — both patchers fire
    /// over the same `target_sym`. Synthetic instruction bytes
    /// stand in for an ADRP + ADD pair codegen would emit at the
    /// head of a `StringRef` / `StaticStrRef` lowering.
    #[test]
    fn apply_relocs_resolves_page21_and_pageoff12_pair() {
        // Build a leaf function whose bytes we'll hand-pack: ADRP
        // at offset 0, ADD at offset 4, RET at offset 8. The two
        // reloc kinds attach to the matching offsets.
        let mut caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));
        // Overwrite the body to be a 12-byte sequence carrying an
        // ADRP + ADD + RET. We only care that apply_relocs touches
        // the right bytes; the body shape is contrived.
        caller.bytes = vec![
            0x00, 0x00, 0x00, 0x90, // ADRP X0, #0 (immlo+immhi zeroed)
            0x00, 0x00, 0x00, 0x91, // ADD X0, X0, #0
            0xC0, 0x03, 0x5F, 0xD6, // RET
        ];
        caller.relocs.clear();
        caller.relocs.push(Reloc {
            byte_offset: 0,
            kind: RelocKind::Page21 {
                target_sym: crate::symbol::test_symbol("_str_lit_0"),
            },
        });
        caller.relocs.push(Reloc {
            byte_offset: 4,
            kind: RelocKind::PageOff12 {
                target_sym: crate::symbol::test_symbol("_str_lit_0"),
            },
        });

        // Place caller at page 0x100000, target string at page
        // 0x101000 + offset 0x123. So page displacement = +0x1000
        // and PAGEOFF12 imm12 = 0x123.
        let fn_vaddrs = vec![0x100000];
        let mut sym = SymTable::new();
        sym.test_define("_str_lit_0", 0x101123);

        let out = apply_relocs(
            std::slice::from_ref(&caller),
            &fn_vaddrs,
            &sym,
            NamedSlots::All,
        );

        // ADRP: immlo = 1 (bit 30..29 = 0b01), immhi = 0. Base
        // ADRP X0 word = 0x90000000 → patched = 0xB0000000.
        let adrp = u32::from_le_bytes(out[0].bytes[0..4].try_into().unwrap());
        assert_eq!(adrp, 0xB000_0000, "ADRP patched with +1 page");

        // ADD: imm12 = 0x123 → bit 21..10 = 0x123 << 10 = 0x48C00.
        // Base ADD X0,X0,#0 = 0x91000000 → patched = 0x91048C00.
        let add = u32::from_le_bytes(out[0].bytes[4..8].try_into().unwrap());
        assert_eq!(add, 0x9104_8C00);
        assert_eq!((add >> 10) & 0xFFF, 0x123);

        // RET untouched.
        let ret = u32::from_le_bytes(out[0].bytes[8..12].try_into().unwrap());
        assert_eq!(ret, 0xD65F_03C0);
    }

    /// Symbol resolution preference: if a target name matches a
    /// defined function AND lives in sym_table, the defined
    /// function's vaddr wins. This keeps in-source intrinsics
    /// (when later torajs adds intrinsic-inlining) from being
    /// shadowed by an accidental staticlib symbol export.
    #[test]
    fn apply_relocs_defined_function_wins_over_sym_table() {
        let mut caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));
        // Replace the FuncId reloc with a Page21 targeting "_foo"
        // — same name as the defined callee.
        caller.bytes = vec![
            0x00, 0x00, 0x00, 0x90, // ADRP X0, #0
            0xC0, 0x03, 0x5F, 0xD6, // RET
        ];
        caller.relocs.clear();
        caller.relocs.push(Reloc {
            byte_offset: 0,
            kind: RelocKind::Page21 {
                target_sym: crate::symbol::test_symbol("_foo"),
            },
        });

        let foo = crate::symbol::compile_test_function(&build_foo_returns_7());

        // Defined _foo at page 0x100000, _caller at 0x200000.
        // sym_table also lists "_foo" at a bogus 0xDEAD_PAGE —
        // must NOT win.
        let fn_vaddrs = vec![0x100000, 0x200000];
        let mut sym = SymTable::new();
        sym.test_define("_foo", 0xDEAD_0000);

        let out = apply_relocs(&[foo, caller], &fn_vaddrs, &sym, NamedSlots::All);

        let adrp = u32::from_le_bytes(out[1].bytes[0..4].try_into().unwrap());
        // Site page = _caller page (0x200000); target page = _foo
        // page (0x100000). Page displacement = -0x100000 B = -256
        // pages → imm21 = -256 = 0x1FFF00 (21-bit two's complement).
        //   immlo = imm21 & 0b11   = 0
        //   immhi = (imm21 >> 2) & 0x7FFFF = 0x7FFC0
        //   patched bits = (immhi << 5) = 0x00FFF800
        // patched = 0x90000000 | 0x00FFF800 = 0x90FFF800.
        assert_eq!(adrp, 0x90FF_F800);
        // Sanity: extract back and confirm imm21 = -256.
        let immlo = (adrp >> 29) & 0b11;
        let immhi = (adrp >> 5) & 0x7_FFFF;
        let imm21_u = (immhi << 2) | immlo;
        let imm21 = ((imm21_u as i32) << 11) >> 11;
        assert_eq!(imm21, -256);
    }

    /// AbsPtr64: 8-byte slot in a data section gets written with
    /// the target's full virtual address, little-endian.
    #[test]
    fn apply_relocs_writes_unsigned64_data_slot() {
        let mut caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));
        // 8-byte zero-filled data slot followed by a RET (not
        // executable, just shape).
        caller.bytes = vec![
            0, 0, 0, 0, 0, 0, 0, 0, //
            0xC0, 0x03, 0x5F, 0xD6, // RET
        ];
        caller.relocs.clear();
        caller.relocs.push(Reloc {
            byte_offset: 0,
            kind: RelocKind::AbsPtr64 {
                target_sym: crate::symbol::test_symbol("_vtable_Foo"),
            },
        });

        let fn_vaddrs = vec![0x100000];
        let mut sym = SymTable::new();
        sym.test_define("_vtable_Foo", 0x0000_0002_DEAD_BEEF);

        let out = apply_relocs(
            std::slice::from_ref(&caller),
            &fn_vaddrs,
            &sym,
            NamedSlots::All,
        );

        assert_eq!(
            &out[0].bytes[0..8],
            &[0xEF, 0xBE, 0xAD, 0xDE, 0x02, 0x00, 0x00, 0x00]
        );
        // RET untouched.
        assert_eq!(
            u32::from_le_bytes(out[0].bytes[8..12].try_into().unwrap()),
            0xD65F_03C0
        );
    }

    /// A declaration slot answers its own name only when every slot
    /// is named; otherwise the name goes to the table.
    #[test]
    fn declaration_slots_answer_their_name_only_under_all() {
        let mut decl = crate::symbol::compile_test_function(&build_foo_returns_7());
        decl.name = crate::symbol::test_function("__torajs_decl");
        decl.bytes.clear();
        decl.relocs.clear();
        let funcs = [decl];
        let fn_vaddrs = [0];
        let mut sym = SymTable::new();
        sym.test_define("__torajs_decl", 0x4000);
        let all = Targets::new(&funcs, &fn_vaddrs, &sym, NamedSlots::All);
        assert_eq!(all.lookup(&crate::symbol::test_symbol("__torajs_decl")), 0);
        let defined = Targets::new(&funcs, &fn_vaddrs, &sym, NamedSlots::Defined);
        assert_eq!(
            defined.lookup(&crate::symbol::test_symbol("__torajs_decl")),
            0x4000
        );
    }

    /// `__torajs_fn_<i>` / `__torajs_boxed_<i>` resolve to
    /// `fn_vaddrs[i]` over a same-named table entry; a spelling the
    /// aliases never use, or an index past the fns, goes to the table.
    #[test]
    fn fn_addr_aliases_resolve_off_the_vaddr_table() {
        let funcs = [
            crate::symbol::compile_test_function(&build_foo_returns_7()),
            crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0))),
        ];
        let fn_vaddrs = [0x10_0000, 0x10_0020];
        let mut sym = SymTable::new();
        sym.test_define("__torajs_fn_1", 0xDEAD);
        sym.test_define("__torajs_fn_01", 0x1111);
        sym.test_define("__torajs_boxed_2", 0x2222);
        let targets = Targets::new(&funcs, &fn_vaddrs, &sym, NamedSlots::All);
        let at = |name: &str| targets.lookup(&crate::symbol::test_symbol(name));
        assert_eq!(at("__torajs_fn_0"), 0x10_0000);
        assert_eq!(at("__torajs_fn_1"), 0x10_0020);
        assert_eq!(at("__torajs_boxed_1"), 0x10_0020);
        assert_eq!(at("__torajs_fn_01"), 0x1111);
        assert_eq!(at("__torajs_boxed_2"), 0x2222);
    }

    #[test]
    #[should_panic(expected = "unresolved symbol")]
    fn apply_relocs_panics_on_unresolved_extern() {
        let mut caller = crate::symbol::compile_test_function(&build_caller_calls_foo(FuncId(0)));
        caller.relocs.clear();
        caller.relocs.push(Reloc {
            byte_offset: 8,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol("_does_not_exist")),
            },
        });

        let _ = apply_relocs(
            std::slice::from_ref(&caller),
            &[0x100000],
            &SymTable::new(),
            NamedSlots::All,
        );
    }

    #[test]
    #[should_panic(expected = "fn_vaddrs must have one entry per CompiledFunction")]
    fn apply_relocs_panics_on_vaddr_count_mismatch() {
        let foo = crate::symbol::compile_test_function(&build_foo_returns_7());
        let _ = apply_relocs(
            std::slice::from_ref(&foo),
            &[],
            &SymTable::new(),
            NamedSlots::All,
        );
    }
}

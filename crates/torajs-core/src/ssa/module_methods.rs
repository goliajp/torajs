//! `impl Module` (interning + pretty-print roots) and the SSA-side
//! type / global definitions (`Module` / `StringLiteral` / `DataGlobal`
//! / `ClassLayoutMeta` / `VtableGlobal` / etc). `StringLiteral` and
//! `demo_fib40` live in the sibling `module_extras.rs`.
//!
//! Extracted from `ssa.rs` (2026-05-25, god-file decomp batch 16).

use std::fmt::Write;

use crate::ast::PropKey;

use super::module_class_layouts::ClassLayoutMeta;
use super::{ArrId, ArrLayouts, FuncId, Function, SigId, StringId, StructId, Type};

mod baked;
mod pin_facts;
#[cfg(test)]
mod string_literal_tests;
mod target;

pub use baked::{BakedDfa, BakedRegexEntry};
pub use pin_facts::{PinFact, PinRegs, PinScalar, PinWord};
pub use target::TargetFacts;

pub use super::module_extras::StringLiteral;

#[derive(Debug, Clone, Default)]
pub struct Module {
    pub funcs: Vec<Function>,
    /// The program entry lowered from the top level or its async wrapper.
    /// A separately built unit has an init function instead.
    pub program_entry: Option<FuncId>,
    /// The per-class release fns lowering synthesized (`__drop_<C>`,
    /// one per class sid holding an `Obj` field): "dec, free on zero,
    /// NULL passes through" as one call. The e-graph's inliner keeps
    /// them out of line and its retain/release pairing treats a call
    /// to one as a release. Identified by fid, never by name — a user
    /// fn may spell the same one.
    pub class_drop_fns: Vec<FuncId>,
    /// Functions the link keeps although nothing in the program calls
    /// them: each exists to keep what it calls linked (`llvm.used`).
    pub kept_fns: Vec<FuncId>,
    /// The functions code outside a unit compiled on its own calls
    /// directly: its init and its exported faces (empty outside one).
    pub unit_entries: Vec<FuncId>,
    /// The `Error` unit's functions, as stubs or compiled whole (`unit_marks::stub`).
    pub unit_code: Vec<FuncId>,
    /// The bytes of the unit whose code `unit_code` declares, when the program links it.
    pub linked_unit: Option<std::sync::Arc<[u8]>>,
    /// `(declaration, body)`: each call to a `__vd_` declaration is a call to its body,
    /// which the code generator binds in the call's relocation; a body here is entered
    /// from outside the module's direct calls, as a table row is.
    pub vd_binds: Vec<(FuncId, FuncId)>,
    /// The references calls hold on values read out of a place, as lowering left them
    /// (`call_hold`). Read and emptied by the pass that removes the needless ones before
    /// the module leaves lowering.
    pub call_holds: super::CallHolds,
    /// Interned string literals. StringId = index. Backend emits each
    /// as a raw-byte `[N x i8]` global (consumed by `InstKind::StringRef`)
    /// and a Str-shaped global with header / length / encoding flag bit
    /// (consumed by `InstKind::StaticStrRef`), laid out from each
    /// entry's payload bytes and encoding.
    pub strings: Vec<StringLiteral>,
    /// Interned struct layouts — `Vec<(field_name, field_type)>`. Field
    /// order matters (it's the layout). Two structurally-equal types
    /// share a single StructId via `intern_struct`. Layouts can recurse
    /// (a struct field of type `Obj(_)` references back into this Vec).
    pub struct_layouts: Vec<Vec<(PropKey, Type)>>,
    /// Interned `Array<T>` element types. ArrId = index. Two arrays of
    /// the same element type share one ArrId via `intern_arr`.
    pub arr_layouts: ArrLayouts,
    /// Interned fn-pointer signatures `(Vec<param_types>, ret_type)`.
    /// SigId = index. Used by `InstKind::CallIndirect` to look up the
    /// calling convention at codegen. M2 Phase B Stage 2.
    pub signatures: Vec<(Vec<Type>, Type)>,
    /// Phase K.3 — module-level data globals declared by top-level
    /// `let X: T = <init>`. The backend emits one data global per
    /// entry (zero-initialized; the SSA `main` fn runs `<init>` and
    /// `Store`s the result into the slot before any other code). Reads
    /// from named-fn bodies lower to `GlobalRef(name)` + `Load(ty, ...)`;
    /// writes lower to `GlobalRef(name)` + `Store(value, ...)`.
    pub data_globals: Vec<DataGlobal>,
    /// T-24 — per-class virtual-method tables. torajs-link
    /// materializes each as an i64-array rodata global named
    /// `__vtable_<C>`, where slot[i] = the FuncId of
    /// `__cm_<best-owner-of-method[i]>__M` (or None if class C's MRO
    /// has no impl of method[i] — that slot is 0 and never loaded
    /// for this class). Slots are RELATIVE (r506): the link writes
    /// `fn vaddr - table vaddr`, so the table needs no dyld fixup and
    /// lives in `__TEXT`. Class instances stamp the global's address
    /// into `OBJ_VTABLE_OFF (=16)` at construction time;
    /// `__dispatch_<M>` loads `vtable[method_index]`, adds the table
    /// base back, and `CallIndirect`s.
    pub vtable_globals: Vec<VtableGlobal>,
    /// T-26.C — per-class children-offset metadata for the cycle
    /// collector's mark/scan/collect walks. Indexed by `class_tag - 1`
    /// (tag 0 reserved for "not a class"); each entry lists the byte
    /// offsets within the obj where refcounted heap-pointer fields
    /// live. torajs-link materializes this as a runtime global so
    /// torajs-cycle's visit_obj_children can drive a generic
    /// trial-deletion descent without needing per-class generated
    /// fns. Empty array => no class declared in the program (cycle
    /// collection is a no-op).
    pub class_layouts: Vec<ClassLayoutMeta>,
    /// Function-address → declared-name registry. Populated by
    /// `ssa_lower` for every top-level `function foo()` declaration
    /// (and arrow / named function expressions with a knowable
    /// binding context). torajs-link materializes this as a sorted
    /// `__torajs_fn_name_table[]` rodata global so the runtime
    /// helper `__torajs_fn_print_inline(fn_addr)` (see
    /// torajs-anyvalue::inspect Tag::Closure arm + the SSA
    /// dispatcher's Type::FnSig case) can do a binary search and
    /// emit the bun `[Function: name]` form instead of the raw
    /// pointer fallthrough. fn-addr resolution happens at link time
    /// via the same chain-fixup pipeline `user_vtables_layout`
    /// uses, so ASLR slide is honoured on macOS PIE binaries.
    pub fn_name_globals: Vec<FnNameEntry>,
    /// One entry per distinct regex literal: its build-time compiled
    /// image, and its DFA table when the literal is capture-free and
    /// DFA-eligible. The literal's construction
    /// (`__torajs_regex_compile_baked`) decodes the image instead of
    /// parsing the pattern; the link lays each table out as a
    /// `BakedDfaMeta` + `[DfaState; N]` pair in `__DATA_CONST`
    /// (chain-LC rebased for the inner `states_ptr`).
    pub baked_regex_entries: Vec<BakedRegexEntry>,
    /// The functions lowered over an async frame (`suspend`); each
    /// names a descriptor the link lays out like a vtable.
    pub suspend_fns: Vec<super::SuspendFn>,
    /// The runtime calls their frame code makes; `None` when
    /// `suspend_fns` is empty.
    pub suspend_runtime: Option<super::SuspendRuntime>,
    /// The array fields whose cell, length and data pointer hold still
    /// for as long as a group of methods runs on one receiver
    /// (`ssa_lower_pass_2_5::pin_facts`).
    pub pins: Vec<PinFact>,
    /// The cluster members given the pinned registers (`PinRegs`).
    pub pin_regs: PinRegs,
    /// The target the module is lowered for.
    pub target: TargetFacts,
    /// Lowering declared `__torajs_url_inspect_install`, which the link
    /// stubs out while no struct printer is live.
    pub url_inspect_install: bool,
    /// The same for `__torajs_url_params_inspect_install`.
    pub url_params_inspect_install: bool,
    /// The same for `__torajs_blob_inspect_install`.
    pub blob_inspect_install: bool,
    /// The top-level functions whose bare address this lowering emitted
    /// and that no run-time address lookup it emitted compares with:
    /// each needs a shell (`ssa_lower::shell_request`). Empty when the
    /// module emits no lookup.
    pub shell_requests: std::collections::BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub struct FnNameEntry {
    /// Which fn this entry names. The link-time emitter resolves
    /// this to the fn's final vaddr through the standard symbol
    /// table + chain-fixup path.
    pub fn_id: FuncId,
    /// Surface name as the user wrote it. For top-level `function foo()`
    /// declarations this is `"foo"`; for `let f = () => {}` arrow
    /// expressions assigned to a single binding context, it's the
    /// binding name `"f"`; anonymous closures don't get an entry
    /// (runtime falls back to `[Function (anonymous)]`). A property
    /// key (a class method's row is named by its key, WTF-8).
    pub name: crate::ast::PropKey,
    /// String table id where the name's raw byte payload lives —
    /// `Module::strings[name_sid.0]`. The link layer turns this into
    /// the `__user_string_<sid>` alias for the rodata table's
    /// name_ptr chain-fixup target.
    pub name_sid: StringId,
    /// ES-spec `Function.length` — the count of leading params
    /// before the first default / rest param (chunk 716). Rides the
    /// rodata entry's former `_pad: u32` slot so the runtime
    /// `.length` read answers it without an ABI size change.
    pub arity: u32,
    /// RFC 20260719-fn-tostring-source B3b — string table id of the
    /// type-erased source text (`fn_source_erase::erase_types` over
    /// the recorded decl span), or `None` when the decl carries the
    /// (0,0) sentinel span (synthesized forwarders / bound wrappers).
    /// The link layer bakes it as the entry's `src_ptr` chain-fixup
    /// target; `None` emits a NULL src_ptr the runtime treats as
    /// "no source recorded".
    pub src_sid: Option<StringId>,
    /// ES `String.length` of the erased source (code units — same
    /// contract as the interned literal's `length`). 0 when
    /// `src_sid` is `None`.
    pub src_len: u32,
}

#[derive(Debug, Clone)]
pub struct DataGlobal {
    pub name: String,
    pub ty: Type,
    pub kind: DataGlobalKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DataGlobalKind {
    Binding,
    FnCell { of: String, naked: bool },
}

#[derive(Debug, Clone)]
pub struct VtableGlobal {
    /// Surface-level class name (`"Animal"`, `"Promise"`, etc.). The
    /// emitted symbol is `__vtable_<class_name>`.
    pub class_name: String,
    pub kind: TableKind,
    /// Slot[i] = the `__cm_<X>__<method[i]>` fn for whichever class
    /// X is the deepest ancestor of `class_name` (incl. itself) that
    /// has an own impl. None = no impl in MRO; the slot is null.
    /// Length matches `ast.method_index`'s entry count.
    pub fn_ids: Vec<Option<FuncId>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableKind {
    Dispatch,
    ThenTwins,
}

impl VtableGlobal {
    /// Preserve the symbol shared by both table spellings in the legacy linker.
    pub fn uses_legacy_twin_symbol(&self) -> bool {
        self.kind == TableKind::ThenTwins || self.class_name == super::THEN_TWINS_TABLE
    }
}

impl Module {
    pub fn add_function(&mut self, f: Function) -> FuncId {
        let id = FuncId(self.funcs.len() as u32);
        self.funcs.push(f);
        id
    }

    pub fn func_name(&self, id: FuncId) -> &str {
        &self.funcs[id.0 as usize].name
    }

    pub fn fn_origin(&self, id: FuncId) -> super::FnOrigin {
        self.funcs[id.0 as usize].origin
    }

    /// Intern a raw byte buffer as a Latin-1 string literal. Used by
    /// demo / test fixtures + callers that already hold an
    /// encoded byte payload; full encoding decisions go through
    /// `ssa_lower::encode_literal` instead.
    pub fn intern_string(&mut self, bytes: Vec<u8>) -> StringId {
        let id = StringId(self.strings.len() as u32);
        self.strings.push(StringLiteral::from_latin1_bytes(bytes));
        id
    }

    pub fn string_bytes(&self, id: StringId) -> &[u8] {
        &self.strings[id.0 as usize].bytes
    }

    /// Intern a struct layout. Returns an existing StructId if a
    /// structurally-equal layout was already registered, else allocates
    /// a fresh one. Field-name order matters — `{x, y}` ≠ `{y, x}`.
    pub fn intern_struct(&mut self, layout: Vec<(PropKey, Type)>) -> StructId {
        for (i, existing) in self.struct_layouts.iter().enumerate() {
            if *existing == layout {
                return StructId(i as u32);
            }
        }
        let id = StructId(self.struct_layouts.len() as u32);
        self.struct_layouts.push(layout);
        id
    }

    pub fn struct_layout(&self, id: StructId) -> &[(PropKey, Type)] {
        &self.struct_layouts[id.0 as usize]
    }

    /// Byte size of a struct, given the MVP's flat 8-byte-per-field rule.
    /// (P2.4.c restriction: only Copy fields, all stored in 8-byte slots
    /// regardless of actual field type. P2.4.d will reduce padding for
    /// smaller types.)
    pub fn struct_size(&self, id: StructId) -> u64 {
        self.struct_layout(id).len() as u64 * 8
    }

    /// Intern an `Array<T>` element type. Returns the existing ArrId if
    /// the same element type was already registered.
    pub fn intern_arr(&mut self, elem: Type) -> ArrId {
        self.arr_layouts.intern(elem)
    }

    pub fn arr_elem(&self, id: ArrId) -> Type {
        self.arr_layouts[id.0 as usize]
    }

    pub fn signature(&self, id: SigId) -> &(Vec<Type>, Type) {
        &self.signatures[id.0 as usize]
    }

    /// Pretty-print to stdout. Format is intentionally LLVM-IR-shaped so a
    /// reader who knows LLVM IR can read this without a guide.
    pub fn print(&self) {
        let mut buf = String::new();
        self.write_to(&mut buf).unwrap();
        print!("{buf}");
    }

    pub fn write_to(&self, w: &mut String) -> std::fmt::Result {
        for (i, f) in self.funcs.iter().enumerate() {
            if i > 0 {
                writeln!(w)?;
            }
            f.write_to(w, self)?;
        }
        Ok(())
    }
}

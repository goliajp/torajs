//! The link configuration every executable format reads, and the
//! format-independent entry types it carries.

use crate::symbol::lt::CompiledFunction;
use torajs_codegen::frame::FrameLayout;

use crate::format::ObjectFormat;
use crate::symbol::Symbol;

/// A compiled function as the link takes it: its name a definition,
/// its reloc targets symbols.
pub type LinkFn = CompiledFunction;
use crate::resolve::SymTable;
use torajs_target::Isa;

pub use crate::dead_strip_elide::{
    CallReplacement, ElidableSite, Guard, GuardedStub, SiteShape, StubCode,
};
pub use crate::exec_user_entries::{
    UserBakedRegexEntry, UserClassLayoutEntry, UserClassNameEntry, UserDataGlobalEntry,
    UserFieldMetaEntry, UserFnNameEntry, UserMethodMetaEntry, UserStringEntry, UserStringKind,
    UserVtableEntry,
};
pub use crate::text_payload::UserLoops;

impl StubCode {
    /// A leaf body that calls nothing.
    pub fn leaf(bytes: &[u8]) -> Self {
        StubCode {
            bytes: bytes.to_vec(),
            relocs: Vec::new(),
            frame: FrameLayout::leaf_no_spill(),
        }
    }
}

/// Configuration for a link, Mach-O (`link_to_exec_with_archives`)
/// or ELF (`link_elf`) — caller supplies the per-fn
/// codegen output, the entry-point symbol name (e.g. `"_main"`),
/// and a symbol table for any externs the relocs reference.
#[derive(Debug, Clone)]
pub struct LinkConfig<F> {
    /// The executable format, a type: `tr build` picks it once.
    pub format: F,
    /// Compiled functions in `FuncId` order — `funcs[i]`
    /// corresponds to `FuncId(i)`.
    pub funcs: Vec<LinkFn>,
    /// The loops of the user functions that have any, held apart from
    /// `funcs`, which the elision clones every round.
    pub user_loops: std::sync::Arc<UserLoops>,
    /// Entry-point symbol name. Must match one of `funcs[i].name`.
    pub entry: Symbol,
    /// Names the caller placed itself, for the linker's resolve pass:
    /// none of them pulls a runtime member or binds a dylib import.
    /// Empty for self-contained binaries.
    pub sym_table: SymTable,
    /// Ad-hoc codesign `Identifier=…` (default `"tora"`).
    pub codesign_ident: String,
    /// S2 dead-strip (RFC 20260824-s2-dead-strip): rewrite the
    /// archives dropping unreachable `__text` atoms before linking.
    /// `tr build` sets `true` (AOT artifacts ship slim); `tr run`
    /// keeps `false` (the pre-pass costs ~tens of ms compile time).
    /// `TORAJS_LINK_DEADSTRIP=1|0` overrides in both directions.
    pub dead_strip: bool,
    /// ld64 `-x`-class symtab policy at the runtime boundary: `true`
    /// writes only the user program's functions to `LC_SYMTAB`, dropping
    /// every member's defined extern (dyld never reads them — 173 KB of
    /// a 273 KB empty program, r498). `tr build` default; `--no-strip`
    /// / `tr run` keep `false` so runtime frames still symbolicate.
    pub strip_member_symbols: bool,
    /// r499/r501 — sites in the user fns the dead-strip pre-pass may
    /// rewrite (a drain `bl` → fixed word; a `__boxed_` mint's
    /// `adrp/add` → `movz #0`) when the guard text is dead once the
    /// site is assumed (module doc in `dead_strip_elide`).
    pub elidable_sites: Vec<ElidableSite>,
    /// r499 — definitions the pre-pass adds to shadow a runtime
    /// member's when that member's guard text is dead with the stub
    /// assumed (same module). Empty = nothing conditional.
    pub guarded_stubs: Vec<GuardedStub>,
    /// The runtime image (`torajs_rtimage::image`): the static-library
    /// archives in Apple `ld64` search order, preprocessed when `tr`
    /// was compiled. An image of no archives for self-contained
    /// binaries. `Cow` so the baked `TORAJS_RUNTIME_IMAGE` static rides
    /// in borrowed; probe / test images stay owned.
    pub image: std::borrow::Cow<'static, [u8]>,
    /// SD-4c-prereq+e0/e1/e2 — `ssa::Module.strings` materialized.
    /// e1/e2 emit rodata to `__TEXT,__cstring` + register sym→vaddr.
    /// Empty default keeps pre-e1 byte streams unchanged.
    pub strings: Vec<UserStringEntry>,
    /// SD-4c-prereq+e4 — `ssa::Module.data_globals` materialized as
    /// `__DATA,__bss` zerofill slots; loader supplies zero bytes.
    /// Requires the has_dyld path; non-empty + !has_dyld → reject.
    /// Empty default preserves pre-e4 byte streams.
    pub data_globals: Vec<UserDataGlobalEntry>,
    /// SD-4c-prereq+e7 / r506 — `__vtable_<C>` tables emitted as
    /// `[N x i64]` rodata sharing `__TEXT,__cstring` with `strings`.
    /// `slot_fids[i] = Some("__torajs_fn_<fid>")` writes
    /// `vaddr-of-fn - table-vaddr` (relative, no fixup); `None` → 0.
    pub vtable_globals: Vec<UserVtableEntry>,
    /// SD-4c-prereq+e8 — per-class `child_offsets` for the cycle
    /// collector (T-26.C); materializes the `__torajs_class_layouts` +
    /// `__torajs_n_class_layouts` pair.
    /// Empty default keeps pre-e8 callers byte-identical.
    pub class_layouts: Vec<UserClassLayoutEntry>,
    /// e8-2c — `true` emits the 4-byte count global + registers both
    /// class_layouts syms even on class-free programs. `tr build` sets
    /// this because it pulls libtorajs_cycle.a; probes default `false`.
    pub force_emit_class_layouts_globals: bool,
    /// Fn-name registry Phase 2 Step 5 — `true` emits the 8-byte count
    /// global (= 0) + registers both fn_name_table syms even on
    /// declaration-free programs. `tr build` sets this because every
    /// staticlib bundle now pulls `libtorajs_fnname.a` transitively
    /// (inspect.rs's Tag::Closure / Type::FnSig arms reference
    /// `__torajs_fn_print_inline`, whose definition pulls the table
    /// extern statics into the worklist). Probes default `false`.
    pub force_emit_fn_name_globals: bool,
    /// Fn-name registry Phase 2 Step 3b.2 — `ssa::Module.fn_name_globals`
    /// materialized as the `__torajs_fn_name_table[]` rodata global
    /// per `fn_name_table_layout.rs`. Each entry pairs a fn body's
    /// `__torajs_fn_<fid>` alias with its name's
    /// `__user_string_<sid>` alias so the link-time chain-fixup
    /// pipeline can resolve both into final vaddrs. Empty default
    /// keeps pre-Phase-2 byte streams unchanged.
    pub fn_name_globals: Vec<UserFnNameEntry>,
    /// W-J Phase A3c — `__torajs_class_name_table[]` rodata global
    /// per `class_name_table_layout.rs`. Each entry pairs an SSA-
    /// assigned `class_tag` (immediate u32) with the source-text
    /// class name's `__torajs_str_dyn_<sid>` alias. Read by the
    /// runtime helper `__torajs_struct_class_name(class_tag)` to
    /// supply the `Name {…}` prefix for Phase D's struct print
    /// walker + future reflection consumers. Empty default keeps
    /// pre-A3c byte streams unchanged.
    pub class_names: Vec<UserClassNameEntry>,
    /// W-J Phase A3c — `true` emits the 8-byte count global (= 0) +
    /// registers both `__torajs_class_name_table` syms even on
    /// class-name-free programs. `tr build` sets this because
    /// `libtorajs_structmeta.a` references the table externs
    /// unconditionally (same rationale as
    /// `force_emit_fn_name_globals`). Probes default `false`.
    pub force_emit_class_names_globals: bool,
    /// V0.2 P14 chunk 7.7 v2 step 12 C2 Phase C-5a — per-literal-RegExp
    /// AOT-baked DFA blob. ssa_lower's Phase C-6 `Expr::Regex` AOT
    /// gate pushes one entry per DFA-eligible literal regex (`/abc/`,
    /// `/foo\d+/g`, ...); torajs-link's Phase C-5b
    /// `user_regex_baked_layout` materialises each as a
    /// `BakedDfaMeta` 32-byte struct + `[DfaState; N]` payload in
    /// `__DATA_CONST`. The user binary calls
    /// `__torajs_regex_compile_baked(image, matchers, meta_ptr, pat)`
    /// with each `__torajs_baked_regex_<index>` symbol as its meta.
    pub baked_regex_entries: Vec<UserBakedRegexEntry>,
}

impl<F: ObjectFormat> LinkConfig<F> {
    /// The instruction set the link is for, the format's: every
    /// relocation of `funcs` must be one its code carries
    /// ([`crate::isa_relocs::check_relocs`]).
    pub fn isa(&self) -> Isa {
        self.format.isa()
    }
}

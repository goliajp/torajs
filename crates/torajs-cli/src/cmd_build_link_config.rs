//! `ssa::Module` -> `LinkConfig`: compiles every function, appends the
//! synthesized ones, stubs the dispatch arms the program never enters,
//! and materializes the user tables. Shared by `tr build` and `tr run`.

use std::sync::Arc;

use crate::cmd_build_extern_relocs::{respell_runtime_literals, rewrite_extern_relocs};
use crate::cmd_build_regex_entries::{build_baked_regex_entries, build_regex_images};
use crate::cmd_build_ssa_string_registries::{
    build_class_layout_entries, build_class_names, build_data_globals, build_fn_name_globals,
    build_user_strings, build_vtable_globals,
};
use crate::cmd_build_synthesize::{
    ENTRY_SYM, USER_MAIN_SYM, synthesize_main_argv_wrapper, synthesize_obj_alloc,
    synthesize_obj_drop_sized,
};
use torajs_codegen::CompiledFunction;
use torajs_codegen::ModuleFacts;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::Complete;
use torajs_codegen::reloc::{CallTarget, RelocKind};
use torajs_core::ssa::{FuncId, Module, THEN_TWINS_TABLE};
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{LinkConfig, UserLoops};
use torajs_link::phase_timer::PhaseTimer;
use torajs_link::resolve::SymTable;
use torajs_target::CapabilitySet;

/// Compile each SSA function to `I`'s machine code + per-fn reloc table.
///
/// The synthesized top-level wrapper ssa_lower emits as "main" needs
/// to surface as the Apple Silicon `_main` entry — renamed after
/// compile (to `_main_user`; the `_main` entry sym goes to the
/// argv-init wrapper synthesized at the tail so `process.argv` /
/// `Bun.argv` see the kernel-supplied argc/argv before the user body
/// runs).
///
/// SSA's `funcs` includes ~370 extern declarations (runtime
/// intrinsics with `is_declaration() == true`). Those have no body
/// and `compile_function` would emit a stub prologue at a zero-byte
/// vaddr, collapsing every extern call onto the same address. The
/// orthodox fix is to leave them in the slot space (so caller FuncIds
/// stay stable) but emit empty bytes AND rewrite any reloc targeting
/// them from `CallTarget::Func(fid)` to `CallTarget::Extern("_name")`
/// so the link layer resolves through the archive symbol table
/// (`___torajs_*` with Apple's `_` prefix). Mirrors how LLVM/clang
/// distinguishes external declarations from internal definitions.
fn compile_module_funcs<F: ObjectFormat, I: Complete>(
    ssa_module: &Module,
) -> (Vec<CompiledFunction>, Arc<UserLoops>) {
    // Indexed by FuncId, like the `funcs` vec below.
    let facts = ModuleFacts::of(ssa_module);
    let mut looped: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
    let mut funcs: Vec<_> = ssa_module
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if f.is_declaration() {
                // Reserve a fn_vaddrs slot with empty bytes so call-site
                // reloc rewrites below preserve FuncId indexing.
                CompiledFunction {
                    name: f.name.clone(),
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                    frame: FrameLayout::leaf_no_spill(),
                    exported: false,
                }
            } else {
                let (cf, loops) = I::compile_module_function(f, FuncId(i as u32), &facts);
                if !loops.is_empty() {
                    looped.push((i, loops));
                }
                cf
            }
        })
        .collect::<Vec<_>>();
    for fid in &ssa_module.kept_fns {
        funcs[fid.0 as usize].exported = true;
    }
    respell_runtime_literals::<F>(&mut funcs);
    rewrite_extern_relocs::<F>(&mut funcs, &ssa_module.funcs);
    funcs.push(synthesize_obj_drop_sized::<F>());
    funcs.push(synthesize_obj_alloc::<F>());
    for cf in funcs.iter_mut() {
        if cf.name == "main" {
            cf.name = USER_MAIN_SYM.to_string();
        }
    }
    funcs.push(synthesize_main_argv_wrapper::<F>(reads_process_args(
        &funcs,
    )));
    let loops = (looped.into_iter())
        .map(|(i, l)| (funcs[i].name.clone(), l))
        .collect();
    (funcs, loops)
}

/// Whether argv init must run: only for a program that can read
/// argc/argv/envp, which only the `__torajs_process_*` intrinsics do;
/// dead-strip then drops torajs-process. The exit every program ends
/// in reads none of them, except the entry clock a census build prints.
fn reads_process_args(funcs: &[CompiledFunction]) -> bool {
    funcs.iter().any(|f| {
        f.relocs.iter().any(|r| match &r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => {
                let name = name.trim_start_matches('_');
                name.starts_with("torajs_process_")
                    && (name != "torajs_process_exit" || cfg!(torajs_census))
            }
            _ => false,
        })
    })
}

pub(crate) fn build_link_config<F: ObjectFormat, I: Complete>(
    format: F,
    ssa_module: &Module,
    image: &'static [u8],
    dead_strip: bool,
    strip_member_symbols: bool,
    deny: CapabilitySet,
) -> LinkConfig<F> {
    let mut t = PhaseTimer::start(1);
    let (mut funcs, user_loops) = compile_module_funcs::<F, I>(ssa_module);
    t.tick("compile_module_funcs");
    // S2-5 blade 2b: stub the arms of the families the program never enters (dispatch judge);
    // TORAJS_DISPATCH_STUB_ALL / _OFF / _NS, TORAJS_LINK_STUB_FORCE=<sym,…> force (diagnostics).
    let class_layouts = build_class_layout_entries::<F>(ssa_module, &mut funcs);
    let vtable_globals = build_vtable_globals(ssa_module, &F::c_symbol(THEN_TWINS_TABLE));
    let mut judged_stubs = Vec::new();
    if crate::cmd_build_dispatch_stubs::stub_all_enabled() {
        crate::cmd_build_dispatch_stubs::append_dispatch_stubs::<F>(
            &mut funcs,
            u16::MAX,
            true,
            true,
        );
        judged_stubs =
            crate::cmd_build_dispatch_stubs::regexp_world_stubs::<F>(true, false, true, true);
    } else if !crate::cmd_build_dispatch_stubs::stub_off() {
        let live = torajs_link::user_dead_strip::live_user_fns(
            &funcs,
            ENTRY_SYM,
            &vtable_globals,
            &class_layouts,
        );
        let j = crate::cmd_build_dispatch_judge::judge(ssa_module, &live);
        crate::cmd_build_dispatch_stubs::append_dispatch_stubs::<F>(
            &mut funcs,
            j.stub_arm_bits,
            j.stub_ns_static || crate::cmd_build_dispatch_stubs::stub_ns_forced(),
            j.stub_printers,
        );
        judged_stubs = crate::cmd_build_dispatch_stubs::regexp_world_stubs::<F>(
            j.stub_regexp_protocol,
            j.regexp_protocol_answers_zero,
            j.stub_regexp_algorithms,
            j.stub_ctor_regexp,
        );
        crate::cmd_build_dispatch_stubs::append_absent_settle_stub::<F>(&mut funcs, ssa_module);
    }
    t.tick("dispatch_stubs");
    let mut strings = build_user_strings(ssa_module);
    let class_names = build_class_names(ssa_module, &mut strings);
    strings.extend(build_regex_images(ssa_module));
    let data_globals = build_data_globals(ssa_module);
    let fn_name_globals = build_fn_name_globals(ssa_module);
    let mut guarded_stubs = crate::cmd_build_elide::guarded_stubs(F::SYMBOL_PREFIX);
    guarded_stubs.extend(judged_stubs);
    guarded_stubs.extend(crate::cmd_build_elide::url_inspect_install_stubs(
        F::SYMBOL_PREFIX,
        ssa_module,
    ));
    let mut cfg = LinkConfig {
        format,
        funcs,
        user_loops,
        entry: ENTRY_SYM.to_string(),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip,
        strip_member_symbols,
        elidable_sites: Vec::new(),
        guarded_stubs,
        // borrowed straight off the baked static; a copy would be a
        // per-build memcpy of the whole runtime
        image: std::borrow::Cow::Borrowed(image),
        strings,
        data_globals,
        vtable_globals,
        class_layouts,
        // tr build bundles libtorajs_cycle.a which references
        // ___torajs_n_class_layouts + ___torajs_class_layouts even on
        // class-free programs — force-emit a 4-byte count global (= 0)
        // and register both syms so the staticlib resolves.
        force_emit_class_layouts_globals: true,
        // Fn-name registry Phase 2 Step 5 — same rationale as
        // `force_emit_class_layouts_globals`. Every staticlib bundle
        // now pulls `libtorajs_fnname.a` transitively (inspect.rs's
        // Tag::Closure / Type::FnSig arms reference
        // `__torajs_fn_print_inline`), and that helper crate
        // unconditionally references the table extern statics —
        // force-emit a zero-count global so they always resolve.
        force_emit_fn_name_globals: true,
        // Fn-name registry Phase 2 Step 3b.4 — converted from
        // `ssa_module.fn_name_globals` (populated by Step 2 at
        // fn-decl lowering, with the name already interned into
        // `ssa_module.strings[entry.name_sid.0]` and the StringId
        // recorded alongside). Each link-layer entry pairs the fn's
        // `__torajs_fn_<fid>` alias (resolved to the fn's vaddr at
        // link time) with its name's
        // `__torajs_str_dyn_<sid>` alias — the RawBytes flavour
        // points at the raw char payload without the 16-byte Str
        // header so the runtime helper can putc each byte directly.
        // `apply_user_string_overrides` registers both flavours
        // downstream. Empty when no top-level fn declarations landed
        // an entry (every decl filtered as mangled / closure-lifted).
        fn_name_globals,
        // W-J Phase A3c — class-name registry built upstream from
        // `ssa_module.class_layouts`. Empty when no named class
        // entries land in the layout array (probes / anonymous-only
        // programs).
        class_names,
        // W-J Phase A3c — same rationale as
        // `force_emit_class_layouts_globals`:
        // `libtorajs_structmeta.a` references the table extern
        // statics unconditionally so `tr build` must emit the
        // zero-count global on class-name-free programs.
        force_emit_class_names_globals: true,
        baked_regex_entries: build_baked_regex_entries(ssa_module),
    };
    // r498 knife 4 — user-fn dead-strip; roots come from the
    // materialized tables in `cfg` itself (module doc in
    // torajs_link::user_dead_strip).
    t.tick("tables");
    torajs_link::user_dead_strip::strip_dead_user_fns(&mut cfg);
    t.tick("user_dead_strip");
    // after the strip: a kernel only a stripped fn called is not reached
    let deny_stubs = crate::cmd_build_deny::deny_stubs(F::SYMBOL_PREFIX, deny, &cfg.funcs);
    cfg.guarded_stubs.extend(deny_stubs);
    // r499/r501 — the drains and the adapter mints become conditional
    // on their guards' liveness (policy in cmd_build_elide). Collected
    // AFTER the strip: a mint in a fn the artifact will not carry has
    // no reloc left to patch.
    cfg.elidable_sites =
        crate::cmd_build_elide::collect_elidable_sites(F::SYMBOL_PREFIX, &cfg.funcs);
    // r502 — and the class register calls, when no class cell leaves
    // its prologue (policy in cmd_build_elide_class).
    cfg.elidable_sites
        .extend(crate::cmd_build_elide_class::class_register_sites(
            F::SYMBOL_PREFIX,
            &cfg.funcs,
            ssa_module,
        ));
    t.tick("elidable_sites");
    cfg
}

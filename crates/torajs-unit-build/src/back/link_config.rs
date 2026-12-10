//! `ssa::Module` -> `LinkConfig`: compiles every function, appends the
//! synthesized ones, stubs the dispatch arms the program never enters,
//! and materializes the user tables. Shared by `tr build` and `tr run`;
//! what depends on the world the program is linked into comes from a
//! [`ClosedWorld`].

use torajs_codegen::isa::Complete;
use torajs_core::ssa::Module;
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{GuardedStub, LinkConfig, UserClassLayoutEntry, UserVtableEntry};
use torajs_link::phase_timer::PhaseTimer;
use torajs_link::resolve::SymTable;
use torajs_link::symbol::lt::CompiledFunction;

use super::compile::compile_module_funcs;
use super::glue::Glue;
use super::regex_entries::{build_baked_regex_entries, build_regex_images};
use super::tables::{
    build_class_layout_entries, build_class_names, build_data_globals, build_fn_name_globals,
    build_user_strings, build_vtable_globals,
};
use super::units::PlacedFacts;

/// The world the program is linked into: which runtime it is placed
/// against, and the judgments that hold only once the whole program is
/// known.
pub trait ClosedWorld {
    /// The runtime image whose members this link places, and whether the
    /// members the program does not reach are stripped.
    fn image(&self) -> (&'static [u8], bool);

    /// Stubs the dispatch arms the program never enters into `funcs`;
    /// returns the judged stubs that shadow runtime members.
    fn dispatch_stubs<F: ObjectFormat, I: Complete + Glue>(
        &self,
        funcs: &mut Vec<CompiledFunction>,
        ssa_module: &Module,
        vtable_globals: &[UserVtableEntry],
        class_layouts: &[UserClassLayoutEntry],
        unit: &[PlacedFacts],
    ) -> Vec<GuardedStub>;

    /// Every stub that shadows a runtime member, `judged` among them.
    fn guarded_stubs<F: ObjectFormat, I: Complete + Glue>(
        &self,
        judged: Vec<GuardedStub>,
        ssa_module: &Module,
        unit: &[PlacedFacts],
    ) -> Vec<GuardedStub>;

    /// What runs after the dead user functions are stripped: the denied
    /// capabilities and the elidable sites.
    fn after_strip<F: ObjectFormat, I: Complete + Glue>(
        &self,
        cfg: &mut LinkConfig<F>,
        ssa_module: &Module,
    );
}

pub fn link_config<F: ObjectFormat, I: Complete + Glue, W: ClosedWorld>(
    format: F,
    ssa_module: &Module,
    world: &W,
    strip_member_symbols: bool,
) -> LinkConfig<F> {
    let (image, dead_strip) = world.image();
    let mut t = PhaseTimer::start(1);
    let (mut funcs, user_loops, placed) = compile_module_funcs::<F, I>(ssa_module, format.isa());
    t.tick("compile_module_funcs");
    let class_layouts = build_class_layout_entries::<F, I>(ssa_module, &mut funcs);
    const THEN_TWINS: torajs_link::symbol::StandIn =
        torajs_link::symbol::StandIn::__torajs_then_twins;
    let vtable_globals =
        build_vtable_globals(ssa_module, &torajs_link::symbol::stand_in::<F>(THEN_TWINS));
    let judged_stubs = world.dispatch_stubs::<F, I>(
        &mut funcs,
        ssa_module,
        &vtable_globals,
        &class_layouts,
        &placed.facts,
    );
    t.tick("dispatch_stubs");
    let mut strings = build_user_strings(ssa_module);
    strings.extend(placed.strings);
    let class_names = build_class_names(ssa_module, &mut strings);
    strings.extend(build_regex_images(ssa_module));
    let mut data_globals = build_data_globals(ssa_module);
    data_globals.extend(placed.data_globals);
    let mut fn_name_globals = build_fn_name_globals(ssa_module);
    fn_name_globals.extend(placed.fn_names);
    let guarded_stubs = world.guarded_stubs::<F, I>(judged_stubs, ssa_module, &placed.facts);
    let mut cfg = LinkConfig {
        format,
        funcs,
        user_loops,
        entry: super::synthesize::entry::<F>().symbol().clone(),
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
        // the bundled libtorajs_cycle.a references
        // ___torajs_n_class_layouts + ___torajs_class_layouts even on
        // class-free programs, so a 4-byte count global (= 0) is always
        // emitted and both syms registered for the staticlib to resolve
        force_emit_class_layouts_globals: true,
        // same reason: every staticlib bundle pulls `libtorajs_fnname.a`
        // transitively (inspect.rs's Tag::Closure / Type::FnSig arms
        // reference `__torajs_fn_print_inline`), and that helper crate
        // references the table extern statics unconditionally
        force_emit_fn_name_globals: true,
        // converted from `ssa_module.fn_name_globals` (filled at fn-decl
        // lowering, the name already interned into
        // `ssa_module.strings[entry.name_sid.0]`). Each link-layer entry
        // pairs the fn's `__torajs_fn_<fid>` alias (resolved to the fn's
        // vaddr at link time) with its name's `__torajs_str_dyn_<sid>`
        // alias; the RawBytes flavour points at the raw char payload
        // without the 16-byte Str header so the runtime helper can putc
        // each byte directly. `apply_user_string_overrides` registers
        // both flavours downstream. Empty when no top-level fn
        // declaration landed an entry (every decl filtered as mangled /
        // closure-lifted). A placed unit's name rows join them.
        fn_name_globals,
        // the class-name registry built from `ssa_module.class_layouts`;
        // empty when no named class lands in the layout array
        class_names,
        // same reason as `force_emit_class_layouts_globals`:
        // `libtorajs_structmeta.a` references the table extern statics
        // unconditionally
        force_emit_class_names_globals: true,
        baked_regex_entries: build_baked_regex_entries(ssa_module),
    };
    // user-fn dead-strip; the roots come from the materialized tables in
    // `cfg` itself
    if std::env::var_os("TORAJS_LINK_SYMBOL_DIAG").is_some() {
        use torajs_link::symbol::{Made, ProgramKind};
        let function_defs = cfg
            .funcs
            .iter()
            .filter(|f| !f.bytes.is_empty())
            .map(|f| &f.name);
        let source_defs = function_defs
            .clone()
            .chain(cfg.data_globals.iter().map(|entry| &entry.sym));
        let leading_percent = source_defs
            .filter(|d| {
                matches!(
                    d.symbol().made(),
                    Made::Program(ProgramKind::Fn { .. } | ProgramKind::Data)
                )
            })
            .filter(|d| d.spelled().starts_with('%'))
            .count();
        let (runtime_prefix, rooted_prefix) = cfg
            .funcs
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.bytes.is_empty())
            .filter(|(_, f)| {
                matches!(
                    f.name.symbol().made(),
                    Made::Program(ProgramKind::Fn { .. })
                ) && f.name.legacy_runtime_prefix()
            })
            .fold((0, 0), |(ordinary, rooted), (slot, _)| {
                if ssa_module
                    .kept_fns
                    .contains(&torajs_codegen::FuncId(slot as u32))
                {
                    (ordinary, rooted + 1)
                } else {
                    (ordinary + 1, rooted)
                }
            });
        eprintln!(
            "link-symbol counts leading_percent={leading_percent} program_runtime_prefix={runtime_prefix} rooted_runtime_prefix={rooted_prefix}"
        );
    }
    t.tick("tables");
    torajs_link::user_dead_strip::strip_dead_user_fns(&mut cfg);
    t.tick("user_dead_strip");
    // after the strip: a kernel only a stripped fn called is not reached,
    // and a site in a fn the artifact will not carry has no reloc left
    // to patch
    world.after_strip::<F, I>(&mut cfg, ssa_module);
    t.tick("elidable_sites");
    cfg
}

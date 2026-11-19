//! The closed world `tr build` and `tr run` link a program into: the
//! dispatch judgment, the guarded stubs, the denied capabilities and the
//! elidable sites the link in `torajs_unit_build::back::link_config`
//! asks for.

use torajs_codegen::CompiledFunction;
use torajs_codegen::isa::Complete;
use torajs_core::ssa::Module;
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::{GuardedStub, LinkConfig, UserClassLayoutEntry, UserVtableEntry};
use torajs_target::CapabilitySet;
use torajs_unit_build::back::glue::Glue;
use torajs_unit_build::back::link_config::ClosedWorld;
use torajs_unit_build::back::synthesize::ENTRY_SYM;
use torajs_unit_build::back::units::PlacedFacts;

/// What the program is linked against, and the capabilities it is
/// denied.
pub(crate) enum World {
    /// The runtime image's archives, every member placed by this link.
    Archives {
        image: &'static [u8],
        dead_strip: bool,
        deny: CapabilitySet,
    },
    /// A runtime linked already, placed by the caller: no dispatch-arm
    /// stubs, as the image's dispatchers are bound to their own arms
    /// already, and `deny` holds by the program calling each denied
    /// kernel's refusal.
    // only an arm64 macOS tr places the prelinked image
    #[cfg_attr(
        not(all(target_arch = "aarch64", target_vendor = "apple")),
        allow(dead_code)
    )]
    Prelinked { deny: CapabilitySet },
}

impl ClosedWorld for World {
    fn image(&self) -> (&'static [u8], bool) {
        match *self {
            World::Archives {
                image, dead_strip, ..
            } => (image, dead_strip),
            World::Prelinked { .. } => (&[][..], false),
        }
    }

    // TORAJS_DISPATCH_STUB_ALL / _OFF / _NS, TORAJS_LINK_STUB_FORCE=<sym,…>
    // force the judgment (diagnostics)
    fn dispatch_stubs<F: ObjectFormat, I: Complete + Glue>(
        &self,
        funcs: &mut Vec<CompiledFunction>,
        ssa_module: &Module,
        vtable_globals: &[UserVtableEntry],
        class_layouts: &[UserClassLayoutEntry],
        unit: &[PlacedFacts],
    ) -> Vec<GuardedStub> {
        let mut judged_stubs = Vec::new();
        if matches!(self, World::Prelinked { .. }) {
            // the prelinked image's dispatchers reach their own arms
        } else if crate::cmd_build_dispatch_stubs::stub_all_enabled() {
            crate::cmd_build_dispatch_stubs::append_dispatch_stubs::<F, I>(
                funcs,
                u16::MAX,
                true,
                true,
            );
            judged_stubs = crate::cmd_build_dispatch_stubs::regexp_world_stubs::<F, I>(
                true, false, true, true,
            );
            judged_stubs.extend(crate::cmd_build_guarded_stubs::buffer_stubs::<I>(
                F::SYMBOL_PREFIX,
                true,
            ));
        } else if !crate::cmd_build_dispatch_stubs::stub_off() {
            let live = torajs_link::user_dead_strip::live_user_fns(
                funcs,
                ENTRY_SYM,
                vtable_globals,
                class_layouts,
            );
            let j = crate::cmd_build_dispatch_judge::judge(ssa_module, &live, unit);
            crate::cmd_build_dispatch_stubs::append_dispatch_stubs::<F, I>(
                funcs,
                j.stub_arm_bits,
                j.stub_ns_static || crate::cmd_build_dispatch_stubs::stub_ns_forced(),
                j.stub_printers,
            );
            judged_stubs = crate::cmd_build_guarded_stubs::judged::<F, I>(&j);
            crate::cmd_build_dispatch_stubs::append_absent_settle_stub::<F, I>(
                funcs, ssa_module, unit,
            );
        }
        judged_stubs
    }

    // stubs shadow runtime members, and the prelinked image has none to shadow
    fn guarded_stubs<F: ObjectFormat, I: Complete + Glue>(
        &self,
        judged: Vec<GuardedStub>,
        ssa_module: &Module,
        unit: &[PlacedFacts],
    ) -> Vec<GuardedStub> {
        if matches!(self, World::Prelinked { .. }) {
            Vec::new()
        } else {
            crate::cmd_build_guarded_stubs::collect::<F, I>(judged, ssa_module, unit)
        }
    }

    fn after_strip<F: ObjectFormat, I: Complete + Glue>(
        &self,
        cfg: &mut LinkConfig<F>,
        ssa_module: &Module,
    ) {
        match *self {
            World::Prelinked { deny } => {
                // no stub shadows a runtime placed already
                crate::cmd_build_deny::retarget_denied(F::SYMBOL_PREFIX, deny, &mut cfg.funcs);
            }
            World::Archives { deny, .. } => {
                let deny_stubs =
                    crate::cmd_build_deny::deny_stubs::<I>(F::SYMBOL_PREFIX, deny, &cfg.funcs);
                cfg.guarded_stubs.extend(deny_stubs);
            }
        }
        // the drains and the adapter mints are conditional on their
        // guards' liveness (policy in cmd_build_elide)
        cfg.elidable_sites =
            crate::cmd_build_elide::collect_elidable_sites(F::SYMBOL_PREFIX, &cfg.funcs);
        // and the class register calls, when no class cell leaves its
        // prologue (policy in cmd_build_elide_class); and the entry's
        // environment capture, when nothing reads it
        cfg.elidable_sites
            .extend(crate::cmd_build_elide_class::class_register_sites(
                F::SYMBOL_PREFIX,
                &cfg.funcs,
                ssa_module,
            ));
        cfg.elidable_sites
            .extend(torajs_unit_build::back::synthesize::entry_site::<I>(
                F::SYMBOL_PREFIX,
                &cfg.funcs,
            ));
    }
}

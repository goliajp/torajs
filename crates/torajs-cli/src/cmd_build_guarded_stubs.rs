//! The guarded stubs a program linked against the runtime archive
//! carries: each shadows a runtime member while its guard says the
//! program cannot reach it (`torajs_link::link_config::GuardedStub`).
//! Moved from `cmd_build_link_config.rs`; the prelinked image has none
//! to shadow, so only the archive link asks.

use torajs_core::ssa::Module;
use torajs_link::format::ObjectFormat;
use torajs_link::link_config::GuardedStub;

use crate::cmd_build_glue::Glue;

/// The policy stubs, the dispatch judgment's `judged` ones and the
/// url-inspect install stubs, in link order.
pub(crate) fn collect<F: ObjectFormat, I: Glue>(
    judged: Vec<GuardedStub>,
    ssa_module: &Module,
) -> Vec<GuardedStub> {
    let mut stubs = crate::cmd_build_elide::guarded_stubs::<I>(F::SYMBOL_PREFIX);
    stubs.extend(judged);
    stubs.extend(crate::cmd_build_elide::url_inspect_install_stubs::<I>(
        F::SYMBOL_PREFIX,
        ssa_module,
    ));
    stubs
}

//! The desugar passes' entry points and the helpers other passes
//! read from them, re-exported at `ast::` by a glob.

pub(crate) use super::desugar_async::UNDEF_SLOT_MARKER;
pub use super::desugar_async::desugar_async;
pub use super::desugar_async_nested_fns::desugar_async_nested_fns;
pub(crate) use super::desugar_async_sm::{stmt_has_await, stmt_suspends};
pub use super::desugar_async_ssa_gate::{body_awaits, mark_async_ssa_fns, record_async_method};
pub use super::desugar_classes::desugar_classes;
pub(crate) use super::desugar_classes_computed_fields::class_has_computed_instance_fields;
pub(crate) use super::desugar_classes_ctor_twin::twin_runs_default;
pub use super::desugar_classes_pass2::route_non_class_new;
pub(crate) use super::desugar_eval::body_owned_exprs;
pub use super::desugar_eval::desugar_eval;
pub use super::desugar_generators::desugar_generators;
pub(crate) use super::desugar_generators_alpha::rebinds_in_stmt;
pub(crate) use super::desugar_generators_any_twin::{
    generator_any_twin, is_generator_any_twin_decl, minted_generator_any_twin,
};
pub use super::desugar_generators_async::inject_async_generator_driver;
pub(crate) use super::desugar_generators_rewrite::GEN_SELF_ALIAS;
pub(crate) use super::desugar_generators_yield_into::expand_yield_into_in_stmt;
pub use super::desugar_objlit_super::{desugar_objlit_super, desugar_objlit_super_early};
pub use super::desugar_using::desugar_using;

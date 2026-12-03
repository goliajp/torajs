//! The global-name test backing [`super::free_vars`].

/// Whether the walk treats `name` as a global rather than a capture: a
/// reference to one inside an arrow body resolves through the
/// checker's ident fallback, and capturing it would rename it out
/// from under that resolution. An enclosing scope that REBINDS one
/// (`const console = […]`, `let process = …`) makes it an ordinary local
/// again — `lift_arrow_fns` asks `scope_chain` and hands the
/// walk those names as `Bound::rebound_globals`.
pub(crate) fn is_global_name(name: &str) -> bool {
    // Compiler-synthesized helpers (`__torajs_date_from_ms`, the
    // arguments materializer, reify hooks, ...) resolve through the
    // checker's ident fallback and lower as intrinsics — capturing
    // one renames it out from under that resolution (a lifted
    // closure inside desugared Date code answered "references
    // unknown identifier `__torajs_date_from_ms`").
    name.starts_with("__torajs_") || crate::globals_table::uncaptured(name)
}

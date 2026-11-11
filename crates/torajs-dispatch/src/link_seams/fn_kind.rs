//! Default resolutions of the function-kind seams: each forwards to
//! torajs-meta's intrinsics of the kind (`genfn` / `asyncfn`).

unsafe extern "C" {
    fn __torajs_genfn_proto_impl(kind: i64) -> u64;
    fn __torajs_genfn_ctor_impl(kind: i64) -> u64;
    fn __torajs_asyncfn_proto_impl() -> u64;
    fn __torajs_asyncfn_ctor_impl() -> u64;
}

/// Default resolution of a generator function's [[Prototype]] /
/// `constructor` (torajs-meta `genfn`): %GeneratorFunction.prototype% /
/// %AsyncGeneratorFunction.prototype% and their constructors (kind 0 /
/// 1), owned. `tr build` stubs both (fam 66) in a program that calls
/// neither directly and none of whose functions mints a generator
/// closure (`cmd_build_guarded_stubs`), so the trio's mint leaves
/// with them.
///
/// # Safety
/// No preconditions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_genfn_proto(kind: i64) -> u64 {
    unsafe { __torajs_genfn_proto_impl(kind) }
}

/// See [`__torajs_genfn_proto`].
///
/// # Safety
/// No preconditions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_genfn_ctor(kind: i64) -> u64 {
    unsafe { __torajs_genfn_ctor_impl(kind) }
}

/// Default resolution of an async function's [[Prototype]] /
/// `constructor` (torajs-meta `asyncfn`): %AsyncFunction.prototype% and
/// %AsyncFunction%, owned. Stubbed (fam 67) like the generator pair,
/// keyed on the async closure mint.
///
/// # Safety
/// No preconditions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_asyncfn_proto() -> u64 {
    unsafe { __torajs_asyncfn_proto_impl() }
}

/// See [`__torajs_asyncfn_proto`].
///
/// # Safety
/// No preconditions.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_asyncfn_ctor() -> u64 {
    unsafe { __torajs_asyncfn_ctor_impl() }
}

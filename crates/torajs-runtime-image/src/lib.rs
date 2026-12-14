//! The runtime staticlibs tr embeds, in link search order. `build.rs`
//! publishes each archive's path to the build scripts of dependents
//! (`links = "torajs_runtime"`); `runtime_staticlib_envs!` names the
//! default image's archives, `runtime_optional_staticlib_envs!` the
//! optional ones and `runtime_inproc_staticlib_envs!` the default ones
//! followed by those only the prelinked image holds.
//! Depending on this crate is also what orders a crate after every one
//! of those archives has been written.

/// Expands to `$m!($($arg,)* "TORAJS_<NAME>_STATICLIB_PATH", ...)` with
/// every runtime staticlib in link search order, so each image built
/// from the archives reads them in one order. The env vars are the
/// paths `build.rs` sets for this crate and publishes to dependents'
/// build scripts as `DEP_TORAJS_RUNTIME_*`; a crate expanding this
/// re-exports them under the same names.
///
/// `runtime_staticlib_envs!(target = "<triple>"; $m ...)` passes
/// `target = "<triple>"` first, which makes `$m` read the archives
/// `build.rs` published for that extra target.
///
/// Adding a new sub-crate to the default image is a single line here,
/// a single line in `build.rs`'s `STATICLIBS` list and a
/// `[dependencies]` line in this package's Cargo.toml. An optional
/// archive is a line in `build.rs`'s `OPTIONAL_STATICLIBS`, which
/// generates `runtime_optional_staticlib_envs!`, and a `[dependencies]`
/// line.
///
/// The allocator override has to be searched first. Every
/// `libtorajs_*.a` bundles its own copy of `core`, and that copy
/// carries the default `__rust_alloc -> __rdl_alloc` shim; the merge
/// is first-archive-wins (ld64 search order), so whichever archive
/// leads the list decides which allocator the whole user binary gets.
/// `torajs-panic-runtime` is the crate holding `#[global_allocator]
/// static GLOBAL: TorajsAllocator`, and it only wins from the front.
/// It also owns `rust_eh_personality` / `__rust_start_panic` / the
/// alloc-error handler, so front is where it belonged anyway.
///
/// It used to sit near the end, which is why user binaries were
/// silently routing every Rust-side Vec/Box/String to libc malloc
/// instead of the mmalloc TLAB — visible only in a leaf-symbol profile
/// as `_xzm_xzone_malloc` / `_xzm_free` frames under
/// `__torajs_jsb_new`, and confirmed by `__rust_alloc: b __rdl_alloc`
/// in the shipped binary. The crate's own comment asserted "this
/// staticlib resolves first"; with the in-house linker that was never
/// true.
#[macro_export]
macro_rules! runtime_staticlib_envs {
    (target = $t:literal; $($m:ident)::+ $(, $arg:literal)*) => {
        $crate::runtime_staticlib_envs!(@names $($m)::+ [target = $t, $($arg,)*])
    };
    ($($m:ident)::+ $(, $arg:literal)*) => {
        $crate::runtime_staticlib_envs!(@names $($m)::+ [$($arg,)*])
    };
    (@names $($m:ident)::+ [$($pre:tt)*] $([$($post:tt)*])?) => {
        $($m)::+!(
            $($pre)*
            "TORAJS_PANIC_RUNTIME_STATICLIB_PATH",
            "TORAJS_SYSCALL_STATICLIB_PATH",
            "TORAJS_FMT_STATICLIB_PATH",
            "TORAJS_IO_STATICLIB_PATH",
            "TORAJS_MEM_STATICLIB_PATH",
            "TORAJS_MMALLOC_STATICLIB_PATH",
            "TORAJS_RC_STATICLIB_PATH",
            "TORAJS_ANYVALUE_STATICLIB_PATH",
            "TORAJS_DISPATCH_STATICLIB_PATH",
            "TORAJS_THROW_STATICLIB_PATH",
            "TORAJS_STR_STATICLIB_PATH",
            "TORAJS_NUM_STATICLIB_PATH",
            "TORAJS_MATH_STATICLIB_PATH",
            "TORAJS_BIGINT_STATICLIB_PATH",
            "TORAJS_ARR_STATICLIB_PATH",
            "TORAJS_DYNOBJ_STATICLIB_PATH",
            "TORAJS_COLLECTIONS_STATICLIB_PATH",
            "TORAJS_WEAK_STATICLIB_PATH",
            "TORAJS_CYCLE_STATICLIB_PATH",
            "TORAJS_MICROTASK_STATICLIB_PATH",
            "TORAJS_PROMISE_STATICLIB_PATH",
            "TORAJS_REGEX_STATICLIB_PATH",
            "TORAJS_DATE_STATICLIB_PATH",
            "TORAJS_CAPTURE_BOX_STATICLIB_PATH",
            "TORAJS_FS_STATICLIB_PATH",
            "TORAJS_META_STATICLIB_PATH",
            "TORAJS_STRUCTMETA_STATICLIB_PATH",
            "TORAJS_PROCESS_STATICLIB_PATH",
            "TORAJS_PANIC_STATICLIB_PATH",
            "TORAJS_VALUE_DROP_STATICLIB_PATH",
            "TORAJS_BUFFER_STATICLIB_PATH",
            "TORAJS_WRAPPER_STATICLIB_PATH",
            "TORAJS_ABORT_STATICLIB_PATH",
            "TORAJS_FNNAME_STATICLIB_PATH",
            "TORAJS_OS_STATICLIB_PATH",
            "TORAJS_CHILD_PROCESS_STATICLIB_PATH",
            "TORAJS_PROCESS_EXT_STATICLIB_PATH",
            "TORAJS_ANYVALUE_OWN_STATICLIB_PATH",
            "TORAJS_REGEXP_LANE_STATICLIB_PATH",
            "TORAJS_REGEXP_PROTOCOL_STATICLIB_PATH",
            "TORAJS_URL_RT_STATICLIB_PATH",
            "TORAJS_TEXT_CODEC_STATICLIB_PATH",
            "TORAJS_SUBTLE_STATICLIB_PATH",
            "TORAJS_TEXT_LEGACY_STATICLIB_PATH",
            "TORAJS_BLOB_RT_STATICLIB_PATH",
            "TORAJS_NET_RT_STATICLIB_PATH",
            "TORAJS_FETCH_STATICLIB_PATH",
            "TORAJS_STR_VIEW_STATICLIB_PATH",
            "TORAJS_TIMER_STATICLIB_PATH",
            $($($post)*)?
        )
    };
}

// `runtime_optional_staticlib_envs!($m $(, $arg)*)` expands to
// `$m!($($arg,)* "TORAJS_<NAME>_STATICLIB_PATH", ...)` over the optional
// archives; build.rs generates it from `OPTIONAL_STATICLIBS`
include!(concat!(env!("OUT_DIR"), "/optional_staticlib_envs.rs"));

// `OPTIONAL_FEATURES`: per optional archive, the prefix of the C symbols
// it exports and the feature it implements; build.rs generates it from
// `OPTIONAL_STATICLIBS`
include!(concat!(env!("OUT_DIR"), "/optional_features.rs"));

// `runtime_inproc_staticlib_envs!($m $(, $arg)*)` expands to what
// `runtime_staticlib_envs!` does, then the archives only the prelinked
// image holds; build.rs generates it from `INPROC_STATICLIBS`
include!(concat!(env!("OUT_DIR"), "/inproc_staticlib_envs.rs"));

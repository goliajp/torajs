//! Build script — publish the path to every runtime crate's
//! `lib<name>.a` as a cargo env var and as `links` metadata
//! (`DEP_TORAJS_RUNTIME_*`), so torajs-cli's build script can hand
//! them to `torajs-rtlinked-macro`, which embeds the runtime image
//! into the `tr` binary. At `tr build` time `torajs-link` links the
//! user program against that image.
//!
//! Why this dance: `tr` is a Rust binary; `tr build` runs on user
//! machines that have no Rust toolchain. Each runtime staticlib
//! has to be baked into `tr` at the build time of `tr` itself.
//!
//! Why env var -> read at compile time (not an OUT_DIR copy): a build
//! script runs without waiting for its package's dependencies to
//! compile, so a copy made here can predate the archive. The archives
//! are read inside torajs-cli's compilation, and that is ordered after
//! each one is written only through a
//! `[dependencies]` edge: cargo does not pipeline a dependency whose
//! crate types include `staticlib` (rustc emits it without a separate
//! `metadata` step), so the dependent starts only once that rustc has
//! finished and cargo has lifted `lib<name>.a` into
//! `target/<profile>/`. A listed archive with no edge is read whenever
//! the scheduler happens to get to it — missing on a clean target,
//! stale on a dirty one — so `main` refuses one.

use std::env;
use std::path::PathBuf;

#[path = "build/compiler_sources.rs"]
mod compiler_sources;
use compiler_sources::COMPILER_SOURCE_FILES;

/// Enumerate every runtime crate that contributes `__torajs_*`
/// symbols to the final `tr build` user binary. A new runtime crate
/// goes in this list, with a matching one-line entry in `staticlibs.rs`'s
/// `runtime_staticlib_envs!` naming `"TORAJS_<NAME>_STATICLIB_PATH"` and
/// a `[dependencies]` entry in this package's Cargo.toml.
const STATICLIBS: &[&str] = &[
    "torajs_syscall",         // aarch64/x86_64 raw syscall trampoline
    "torajs_io",              // 0-libc buffered stdout writer
    "torajs_fmt",             // 0-libc f64 ↔ string conversion
    "torajs_mem",             // 0-libc memcpy/memmove/memcmp linker shims
    "torajs_mmalloc",         // mmap-backed allocator + libc-compat shim
    "torajs_rc",              // refcount + heap-header
    "torajs_anyvalue",        // the `any` value lane (NaN-boxed AnyValue)
    "torajs_dispatch", // any-method dispatch link seam — thin forwarder member a specialized user-.o dispatcher shadows
    "torajs_throw",    // native-error registry + throw helpers
    "torajs_str",      // Str layout + small-Str pool + alloc/free
    "torajs_num",      // Number primitives + Math namespace intrinsics
    "torajs_math", // 0-libc IEEE-754 libm (fmod / pow / sin / cos / ...) — drops libSystem libm import
    "torajs_bigint", // BigInt arbitrary-precision integer
    "torajs_arr",  // Array<T> + Array<Any> substrate
    "torajs_dynobj", // dynamic-property object hashmap
    "torajs_collections", // Map<K,V> + Set + MapIter
    "torajs_weak", // WeakRef + WeakMap + WeakSet substrate
    "torajs_cycle", // Bacon-Rajan trial-deletion cycle collector
    "torajs_microtask", // microtask queue
    "torajs_promise", // Promise surface — alloc/pool/drop/state/then/combinator/queueMicrotask
    "torajs_regex", // ECMAScript regex — parser / Thompson NFA / Pike VM + extern API
    "torajs_fetch", // sync HTTP fetch (libcurl-easy wrapper) — Response heap + drop
    "torajs_date", // Date class — heap layout + ctors / getters / setters / ISO format
    "torajs_capture_box", // refcounted 16B capture box for escape-captured let slots
    "torajs_fs", // synchronous filesystem substrate (readFileSync / writeFileSync / mkdirSync / ...)
    "torajs_meta", // runtime metadata + reflection — fnprops side table + class/proto registries + getPropertyDescriptor / getPrototypeOf
    "torajs_structmeta", // struct-layout reflection read-side over __torajs_class_layouts — layout_lookup / field_name / field_info / field_find
    "torajs_process", // process surface — exit / cwd / env / argv / platform / stdout.write / stderr.write
    "torajs_panic",   // central fatal-error helper — stderr msg + symbolicated backtrace + exit
    "torajs_panic_runtime", // custom #![panic_runtime] + #[panic_handler] replacing std default — strips ~150 KiB backtrace/demangle/path/io/Thread tree from user binaries
    "torajs_value_drop",    // universal heap-typed drop dispatch — type_tag → per-type _drop
    "torajs_buffer",        // ArrayBuffer / TypedArray / DataView substrate
    "torajs_wrapper", // primitive-wrapper heap objects (NumberWrapper / StringWrapper / BooleanWrapper)
    "torajs_abort",   // panic-free abort helper — write(2)+abort(); replaces Rust panic infra
    "torajs_print", // console primitives (print_bool / print_i64 / print_f64) — co-linked by torajs-link at `tr build`.
    "torajs_fnname", // fn-name registry runtime helper — looks up fn body vaddr in __torajs_fn_name_table[] and emits [Function: <name>] / [Function (anonymous)] for inspect
    "torajs_anyvalue_own", // the own walk of the any -> class-slot object cast behind its two entries; near last, so every member it shares resolves to the archive that owns it
    "torajs_regexp_lane", // the RegExp protocol seam's body (kernel lane or algorithm); near last, so every member it shares resolves to the archive that owns it
    "torajs_regexp_protocol", // RegExp protocol algorithms + ctor build behind two seams; last, so every member it shares resolves to the archive that owns it
];

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set by cargo"));
    require_dependency_edges();

    // OUT_DIR layout (cargo internal):
    //   <target>/<profile>/build/<crate>-<hash>/out
    // Pop 3 to reach <target>/<profile>/ where cargo emits
    // library artifacts (lib*.rlib, lib*.a, ...).
    let mut target_profile_dir = out_dir.clone();
    for _ in 0..3 {
        target_profile_dir.pop();
    }
    // The checks that two phases agree, which cost compile time: on in
    // the `iter` gate build and the test builds only, so neither the
    // release tr nor a `release-vanilla` control carries them.
    if target_profile_dir
        .file_name()
        .is_some_and(|p| p == "iter" || p == "debug")
    {
        println!("cargo::rustc-cfg=torajs_checks");
    }

    for name in STATICLIBS {
        let filename = format!("lib{name}.a");
        let src = target_profile_dir.join(&filename);
        // Emit the absolute path as a compile-time env var and as
        // `links` metadata, which torajs-cli's build script re-exports
        // for the runtime-image macros. Uppercase the sub-crate name
        // to match Cargo's env-var conventions.
        let env_name = format!("{}_STATICLIB_PATH", name.to_uppercase());
        println!("cargo:rustc-env={}={}", env_name, src.display());
        println!("cargo::metadata={}={}", env_name, src.display());
        // `cargo:rerun-if-env-changed` ensures rustc re-runs the
        // crate that consumes this env var whenever cargo's env
        // for it changes. Combined with the always-rerun sentinel
        // below, this keeps the embed in sync across edits.
        println!("cargo:rerun-if-env-changed={}", env_name);
    }
    publish_extra_targets(&target_profile_dir);

    // NO always-rerun sentinel here, deliberately.
    //
    // This used to be `cargo:rerun-if-changed=NULL_FORCE_RERUN` — the
    // documented "always rerun" idiom — to make a sub-crate's staticlib
    // edit reach this crate. The note beside it said an unconditional
    // rerun was "essentially free" because the script body is a handful
    // of printlns. That accounted for the script and not for what cargo
    // does with it: a dirty build script makes every downstream unit
    // dirty too, so each no-op `cargo build --workspace --release`
    // rebuilt torajs-core, -egraph, -codegen, -obj, -link and `tr` —
    // 72 seconds to compile nothing at all, in front of every gate,
    // sweep and scan (measured 2026-09-07, cargo's own
    // `fingerprint=info` naming MissingFile{NULL_FORCE_RERUN} as the
    // root and StaleDepFingerprint for all fivedownstream units).
    //
    // What it was protecting is already covered: the runtime-image
    // macros read each `lib<name>.a` while torajs-cli compiles and
    // track it as a build input, so cargo re-runs that crate when one
    // changes — one `cargo build --workspace` picks a runtime-crate
    // edit up without any sentinel. A staticlib freshness check over
    // the target directory is the mechanical test that this stays
    // true.

    // Compute a compiler-source fingerprint for the per-fixture .o
    // cache key (B-1 phase 2). Hash every `.rs` file that affects
    // codegen output; emit as `TORAJS_COMPILER_REV` so the cli can
    // put it in the cache key. Substrate ships don't change these
    // files → cache stays warm across substrate ships, even though
    // `tr` binary mtime does change. Compiler-logic ships (touching
    // ssa_lower / check / etc.) flip the hash and invalidate the
    // cache — correct semantics.
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for rel in COMPILER_SOURCE_FILES {
        // Each file's path AND bytes go in. Path catches reorders;
        // bytes catch content edits.
        rel.hash(&mut h);
        match std::fs::read(rel) {
            Ok(bytes) => bytes.hash(&mut h),
            Err(e) => {
                // Fail the build — silently downgrading to "no compiler
                // hash" would let cache silently serve stale entries
                // across compiler-logic ships.
                panic!("build.rs: cannot read compiler source `{rel}`: {e}");
            }
        }
        // Tell cargo to rerun build.rs when any compiler source changes.
        // Without this, cargo's fingerprint logic might skip rebuilds.
        println!("cargo:rerun-if-changed={rel}");
    }
    println!("cargo:rustc-env=TORAJS_COMPILER_REV={:016x}", h.finish());
}

/// Publish the archives of every extra target named in
/// `TORAJS_EXTRA_TARGETS` (whitespace-separated triples) as
/// `TORAJS_<NAME>_STATICLIB_PATH__<TRIPLE>` (upper case, `-` as `_`),
/// read from `<target-dir>/<triple>/<profile>/`. A triple whose
/// directory does not exist publishes nothing, so a build that only
/// made the host's archives (every dev build) sees no extra target;
/// a directory that does exist must hold every archive.
///
/// Those archives have no `[dependencies]` edge: cargo builds them in
/// a separate invocation per target, and `scripts/release-build.sh`
/// runs those before the host build that reads them.
fn publish_extra_targets(target_profile_dir: &std::path::Path) {
    println!("cargo:rerun-if-env-changed=TORAJS_EXTRA_TARGETS");
    let Ok(extra) = env::var("TORAJS_EXTRA_TARGETS") else {
        return;
    };
    let host = env::var("TARGET").expect("TARGET not set by cargo");
    let profile = target_profile_dir
        .file_name()
        .expect("build.rs: profile directory has a name");
    let parent = target_profile_dir
        .parent()
        .expect("build.rs: profile directory has a parent");
    // `<target-dir>/<profile>` for a host-default build,
    // `<target-dir>/<triple>/<profile>` for one with `--target`
    let target_dir = if parent.file_name() == Some(std::ffi::OsStr::new(&host)) {
        parent.parent().expect("build.rs: target directory")
    } else {
        parent
    };
    for triple in extra.split_whitespace().filter(|t| *t != host) {
        let dir = target_dir.join(triple).join(profile);
        // per archive, present or not: a directory built after this script
        // ran still reruns it (cargo reruns on a path that does not exist)
        for name in STATICLIBS {
            println!(
                "cargo:rerun-if-changed={}",
                dir.join(format!("lib{name}.a")).display()
            );
        }
        if !dir.is_dir() {
            continue;
        }
        let suffix = triple.to_uppercase().replace('-', "_");
        for name in STATICLIBS {
            let env_name = format!("{}_STATICLIB_PATH__{suffix}", name.to_uppercase());
            let src = dir.join(format!("lib{name}.a"));
            // a half-built target directory would otherwise publish a path
            // that the image macro cannot read, or an archive left over
            // from an older build
            assert!(
                src.is_file(),
                "build.rs: extra target `{triple}`: {} exists but has no lib{name}.a \
                 (scripts/release-build.sh builds the extra targets' archives first)",
                dir.display()
            );
            println!("cargo:rustc-env={}={}", env_name, src.display());
            println!("cargo::metadata={}={}", env_name, src.display());
        }
    }
}

/// Every archive in `STATICLIBS` must be a `[dependencies]` entry of
/// this package: the edge is what orders its compile before the read.
fn require_dependency_edges() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let manifest = std::fs::read_to_string("Cargo.toml")
        .expect("build.rs: cannot read torajs-core Cargo.toml");
    let deps = manifest
        .split_once("\n[dependencies]\n")
        .map(|(_, rest)| rest.split("\n[").next().unwrap_or(rest))
        .expect("build.rs: torajs-core Cargo.toml has no [dependencies] table");
    let missing: Vec<String> = STATICLIBS
        .iter()
        .map(|name| name.replace('_', "-"))
        .filter(|pkg| !deps.lines().any(|l| l.starts_with(&format!("{pkg} = "))))
        .collect();
    assert!(
        missing.is_empty(),
        "build.rs: STATICLIBS lists {missing:?} without a [dependencies] edge, \
         so nothing orders their archives before this crate reads them"
    );
}

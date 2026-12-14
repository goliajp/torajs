//! Build script — publish the path to every runtime crate's
//! staticlib (`lib<name>.a`, `<name>.lib` on MSVC) as a cargo env var and as `links` metadata
//! (`DEP_TORAJS_RUNTIME_*`), so the build scripts of torajs-cli and
//! torajs-rtimage-test can hand them to `torajs-rtlinked-macro`, which
//! preprocesses them into a runtime image. tr embeds that image, and at
//! `tr build` time `torajs-link` links the user program against it.
//!
//! Two kinds of archive: `STATICLIBS`, the default image every program
//! links against, and `OPTIONAL_STATICLIBS`, archives a program links
//! only when it names one of their symbols. Both are published the same
//! way on the host and both need a dependency edge; only the default
//! list is built for the extra targets, so the optional archives exist
//! on the host alone. The optional list is also written out as
//! `runtime_optional_staticlib_envs!` (`src/lib.rs` includes it), so its
//! names are spelled once, here. A third list, `INPROC_STATICLIBS`,
//! holds archives only the prelinked image `tr run` maps carries; it is
//! published like the default list on the host and written out as
//! `runtime_inproc_staticlib_envs!`.
//!
//! Why this dance: `tr` is a Rust binary; `tr build` runs on user
//! machines that have no Rust toolchain. Each runtime staticlib
//! has to be baked into `tr` at the build time of `tr` itself.
//!
//! Why env var -> read at compile time (not an OUT_DIR copy): a build
//! script runs without waiting for its package's dependencies to
//! compile, so a copy made here can predate the archive. The archives
//! are read inside the compilation of a crate that depends on this one,
//! and that is ordered after each one is written only through this
//! package's `[dependencies]` edges: cargo does not pipeline a
//! dependency whose crate types include `staticlib` (rustc emits it
//! without a separate `metadata` step), so this crate, and with it every
//! dependent, starts only once that rustc has finished and cargo has
//! lifted `lib<name>.a` into `target/<profile>/`. A listed archive with
//! no edge is read whenever the scheduler happens to get to it —
//! missing on a clean target, stale on a dirty one — so `main` refuses
//! one.

use std::env;
use std::path::PathBuf;

/// Enumerate every runtime crate of the default image, the archives
/// every `tr build` user binary links against. A new runtime crate of
/// that image goes in this list, with a matching one-line entry in
/// `src/lib.rs`'s `runtime_staticlib_envs!` naming
/// `"TORAJS_<NAME>_STATICLIB_PATH"` and a `[dependencies]` entry in this
/// package's Cargo.toml. A crate that only some programs need goes in
/// `OPTIONAL_STATICLIBS` instead.
const STATICLIBS: &[&str] = &[
    "torajs_syscall",         // aarch64/x86_64 raw syscall trampoline
    "torajs_fmt",             // 0-libc f64 ↔ string conversion
    "torajs_io",              // 0-libc buffered stdout writer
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
    "torajs_fnname", // fn-name registry runtime helper — looks up fn body vaddr in __torajs_fn_name_table[] and emits [Function: <name>] / [Function (anonymous)] for inspect
    "torajs_os", // the built-in `os` module's kernels; after torajs_process, so the Str helper it shares resolves to the archive every program links
    "torajs_child_process", // the built-in `child_process` module's kernels; after torajs_process for the same reason
    "torajs_process_ext", // the kernels behind process.pid / execPath / kill; after torajs_process for the same reason
    "torajs_anyvalue_own", // the own walk of the any -> class-slot object cast and the class-crossing entries; near last, so every member it shares resolves to the archive that owns it
    "torajs_regexp_lane", // the RegExp protocol seam's body (kernel lane or algorithm); near last, so every member it shares resolves to the archive that owns it
    "torajs_regexp_protocol", // RegExp protocol algorithms + ctor build behind two seams; near last, so every member it shares resolves to the archive that owns it
    "torajs_url_rt", // the global URL class's parse / component kernels over torajs-url; near last, so every member it shares resolves to the archive that owns it
    "torajs_text_codec", // the global TextEncoder / TextDecoder kernels over torajs-buffer; near last, so every member it shares resolves to the archive that owns it
    "torajs_subtle", // the global crypto.subtle kernels over torajs-crypto and torajs-buffer; near last, so every member it shares resolves to the archive that owns it
    "torajs_text_legacy", // the decode kernels of a TextDecoder of any encoding but UTF-8; near last, so every member it shares resolves to the archive that owns it
    "torajs_blob_rt", // the print hook of the global Blob / File classes; near last, so every member it shares resolves to the archive that owns it
    "torajs_net_rt", // the `http` module's sockets and poll loop over torajs-http1; near last, so every member it shares resolves to the archive that owns it
    "torajs_fetch", // fetch: the host's HTTP client, the runtime's own over torajs-net-rt, Response cell + drop; after torajs_net_rt, so every member it shares resolves to the archive that owns it
    "torajs_str_view", // the String kernels' `_v` twins over substring views; near last, so every member it shares resolves to the archive that owns it
    "torajs_timer", // setTimeout / setInterval timers, the host loop's timer source; last, so every member it shares resolves to the archive that owns it
];

/// Runtime crates only the prelinked image `tr run` maps holds, after
/// every default archive; no `tr build` program links them. A new one is
/// a line here and a `[dependencies]` entry in this package's
/// Cargo.toml; `runtime_inproc_staticlib_envs!` is generated from this
/// list. No extra target builds these archives.
const INPROC_STATICLIBS: &[&str] = &["torajs_codehost"];

/// Runtime crates outside the default image: their archives are linked
/// only into a program that names one of their symbols, and always after
/// every `STATICLIBS` archive, so a member they share with the default
/// image resolves to the default image's copy. A new optional crate is a
/// line here and a `[dependencies]` entry in this package's Cargo.toml;
/// `runtime_optional_staticlib_envs!` and `OPTIONAL_FEATURES` are
/// generated from this list. No extra target builds these archives.
///
/// Each row: the crate, the one feature its archive implements as the
/// user knows it, and the prefix every C symbol the archive exports
/// starts with. A link that misses a name with that prefix, on a target
/// with no copy of the archive, is reported as that feature not being
/// implemented for the target.
const OPTIONAL_STATICLIBS: &[(&str, &str, &str)] = &[
    // the kernels over torajs-flate
    (
        "torajs_flate_rt",
        "CompressionStream / DecompressionStream",
        "__torajs_flate_",
    ),
    // the cells over torajs-shared-mem blocks
    ("torajs_sab", "SharedArrayBuffer", "__torajs_sab_"),
];

fn main() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set by cargo"));
    require_dependency_edges();
    write_optional_envs_macro(&out_dir);
    write_optional_features(&out_dir);
    write_inproc_envs_macro(&out_dir);

    // OUT_DIR layout (cargo internal):
    //   <target>/<profile>/build/<crate>-<hash>/out
    // Pop 3 to reach <target>/<profile>/ where cargo emits
    // library artifacts (lib*.rlib, lib*.a, ...).
    let mut target_profile_dir = out_dir;
    for _ in 0..3 {
        target_profile_dir.pop();
    }

    let host = env::var("TARGET").expect("TARGET not set by cargo");
    for name in STATICLIBS
        .iter()
        .chain(optional_names())
        .chain(INPROC_STATICLIBS)
    {
        let src = target_profile_dir.join(archive_name(&host, name));
        // Emit the absolute path as a compile-time env var and as
        // `links` metadata, which a dependent's build script re-exports
        // for the runtime-image macros. Uppercase the sub-crate name
        // to match Cargo's env-var conventions.
        let env_name = format!("{}_STATICLIB_PATH", name.to_uppercase());
        println!("cargo:rustc-env={}={}", env_name, src.display());
        println!("cargo::metadata={}={}", env_name, src.display());
        // `cargo:rerun-if-env-changed` ensures rustc re-runs the
        // crate that consumes this env var whenever cargo's env
        // for it changes.
        println!("cargo:rerun-if-env-changed={}", env_name);
    }
    publish_extra_targets(&target_profile_dir);

    // No always-rerun sentinel (`rerun-if-changed=NULL_FORCE_RERUN`): a
    // dirty build script dirties every unit downstream of this crate, so
    // a no-op `cargo build --workspace` would recompile torajs-cli each
    // time. A runtime-crate edit still reaches tr because the
    // runtime-image macros read each `lib<name>.a` while torajs-cli
    // compiles and track it as a build input.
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
                dir.join(archive_name(triple, name)).display()
            );
        }
        if !dir.is_dir() {
            continue;
        }
        let suffix = triple.to_uppercase().replace('-', "_");
        for name in STATICLIBS {
            let env_name = format!("{}_STATICLIB_PATH__{suffix}", name.to_uppercase());
            let src = dir.join(archive_name(triple, name));
            // a half-built target directory would otherwise publish a path
            // that the image macro cannot read, or an archive left over
            // from an older build
            assert!(
                src.is_file(),
                "build.rs: extra target `{triple}`: {} exists but has no {} \
                 (scripts/release-build.sh builds the extra targets' archives first)",
                dir.display(),
                archive_name(triple, name)
            );
            println!("cargo:rustc-env={}={}", env_name, src.display());
            println!("cargo::metadata={}={}", env_name, src.display());
        }
    }
}

/// Write `runtime_optional_staticlib_envs!` to `OUT_DIR`: it expands to
/// `$m!($($arg,)* "TORAJS_<NAME>_STATICLIB_PATH", ...)` over
/// `OPTIONAL_STATICLIBS` in list order, one name per line. It has no
/// `target = ` form because no extra target has these archives, and it
/// never names itself through `$crate`: an absolute path to a
/// macro-expanded `#[macro_export]` macro is refused by default.
fn write_optional_envs_macro(out_dir: &std::path::Path) {
    let mut src = String::from(
        "#[macro_export]\n\
         macro_rules! runtime_optional_staticlib_envs {\n    \
         ($($m:ident)::+ $(, $arg:literal)*) => {\n        \
         $($m)::+!(\n            \
         $($arg,)*\n",
    );
    for name in optional_names() {
        src += &format!("            \"{}_STATICLIB_PATH\",\n", name.to_uppercase());
    }
    src += "        )\n    };\n}\n";
    std::fs::write(out_dir.join("optional_staticlib_envs.rs"), src)
        .expect("build.rs: write optional_staticlib_envs.rs");
}

/// Write `runtime_inproc_staticlib_envs!` to `OUT_DIR`: it expands to
/// what `runtime_staticlib_envs!` does, then `INPROC_STATICLIBS`'
/// `"TORAJS_<NAME>_STATICLIB_PATH"` in list order, one name per line.
fn write_inproc_envs_macro(out_dir: &std::path::Path) {
    let mut src = String::from(
        "#[macro_export]\n\
         macro_rules! runtime_inproc_staticlib_envs {\n    \
         ($($m:ident)::+ $(, $arg:literal)*) => {\n        \
         $crate::runtime_staticlib_envs!(@names $($m)::+ [$($arg,)*] [\n",
    );
    for name in INPROC_STATICLIBS {
        src += &format!("            \"{}_STATICLIB_PATH\",\n", name.to_uppercase());
    }
    src += "        ])\n    };\n}\n";
    std::fs::write(out_dir.join("inproc_staticlib_envs.rs"), src)
        .expect("build.rs: write inproc_staticlib_envs.rs");
}

/// The crate names of `OPTIONAL_STATICLIBS`, in list order.
fn optional_names() -> impl Iterator<Item = &'static &'static str> {
    OPTIONAL_STATICLIBS.iter().map(|(name, _, _)| name)
}

/// Write `OPTIONAL_FEATURES` to `OUT_DIR`: one `(symbol prefix, feature
/// name)` pair per `OPTIONAL_STATICLIBS` row, in list order.
fn write_optional_features(out_dir: &std::path::Path) {
    let mut src = String::from(
        "/// Per optional runtime archive, in `runtime_optional_staticlib_envs!`\n\
         /// order: the prefix of the C symbols it exports and the feature it\n\
         /// implements, as the user knows it.\n\
         pub const OPTIONAL_FEATURES: &[(&str, &str)] = &[\n",
    );
    for (_, feature, prefix) in OPTIONAL_STATICLIBS {
        src += &format!("    ({prefix:?}, {feature:?}),\n");
    }
    src += "];\n";
    std::fs::write(out_dir.join("optional_features.rs"), src)
        .expect("build.rs: write optional_features.rs");
}

/// Every archive in `STATICLIBS`, `OPTIONAL_STATICLIBS` and
/// `INPROC_STATICLIBS` must be a
/// `[dependencies]` entry of this package, one per line: the edge is
/// what orders its compile before the read.
fn require_dependency_edges() {
    println!("cargo:rerun-if-changed=Cargo.toml");
    let manifest = std::fs::read_to_string("Cargo.toml")
        .expect("build.rs: cannot read torajs-runtime-image Cargo.toml");
    let deps = manifest
        .split_once("\n[dependencies]\n")
        .map(|(_, rest)| rest.split("\n[").next().unwrap_or(rest))
        .expect("build.rs: torajs-runtime-image Cargo.toml has no [dependencies] table");
    let missing: Vec<String> = STATICLIBS
        .iter()
        .chain(optional_names())
        .chain(INPROC_STATICLIBS)
        .map(|name| name.replace('_', "-"))
        .filter(|pkg| !deps.lines().any(|l| l.starts_with(&format!("{pkg} = "))))
        .collect();
    assert!(
        missing.is_empty(),
        "build.rs: STATICLIBS / OPTIONAL_STATICLIBS / INPROC_STATICLIBS list {missing:?} without a [dependencies] edge, \
         so nothing orders their archives before this crate reads them"
    );
}

/// The file name rustc gives crate `name`'s staticlib on `triple`: the
/// target's `staticlib-prefix` and `staticlib-suffix`, which are `""`
/// and `.lib` on the MSVC targets and `lib` and `.a` everywhere torajs
/// builds otherwise.
fn archive_name(triple: &str, name: &str) -> String {
    if triple.ends_with("-windows-msvc") {
        format!("{name}.lib")
    } else {
        format!("lib{name}.a")
    }
}

//! Re-export the runtime staticlib paths torajs-runtime-image's build script
//! publishes (`DEP_TORAJS_RUNTIME_<NAME>_STATICLIB_PATH`) as rustc env
//! vars of this crate, under the names `runtime_staticlib_envs!` lists,
//! so `runtime_image!` and `runtime_linked_image!` read the archives
//! that build script names; and generate, from the target table, the
//! runtime image of every extra target those paths name.

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=tr.order");
    // tr.order packs the functions `tr build` executes into the fewest pages;
    // the link map next to the binary lets scripts/order-file.sh tell when the
    // names in it have gone stale (nothing matched, nothing moved).
    // `-order_file` and `-map` are ld64 flags: GNU ld reads `-map` as
    // `-m ap`, so other targets link without an order file
    if std::env::var("CARGO_CFG_TARGET_VENDOR").unwrap() == "apple" {
        let manifest = std::env::var("CARGO_MANIFEST_DIR").unwrap();
        println!("cargo::rustc-link-arg-bin=tr=-Wl,-order_file,{manifest}/tr.order");
        let mut profile_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        for _ in 0..3 {
            profile_dir.pop();
        }
        println!(
            "cargo::rustc-link-arg-bin=tr=-Wl,-map,{}/tr.map",
            profile_dir.display()
        );
    }
    // chained fixups: dyld binds and rebases tr from page chains instead of
    // running opcode streams at every start; the format loads on macOS 11,
    // tr's deployment target, but the linker only picks it unasked from 13
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "macos") {
        println!("cargo::rustc-link-arg-bin=tr=-Wl,-fixup_chains");
    }
    // an extra target's archives (`TORAJS_EXTRA_TARGETS`) arrive under
    // `..._STATICLIB_PATH__<TRIPLE>`; each such target gets a runtime
    // image of its own (`runtime_images.rs`)
    let mut n = 0;
    let mut published = std::collections::BTreeSet::new();
    for (key, path) in std::env::vars() {
        if let Some(name) = key.strip_prefix("DEP_TORAJS_RUNTIME_") {
            println!("cargo::rustc-env={name}={path}");
            n += 1;
            if let Some((_, suffix)) = name.split_once("_STATICLIB_PATH__") {
                published.insert(suffix.to_string());
            }
        }
    }
    assert!(n > 0, "torajs-runtime-image published no staticlib paths");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    std::fs::write(out.join("runtime_images.rs"), extra_images(&published))
        .expect("build.rs: write runtime_images.rs");
}

/// The `<TRIPLE>` suffix torajs-core's build script gives an extra
/// target's archive paths: upper case, `-` as `_`.
fn suffix(triple: &str) -> String {
    triple.to_uppercase().replace('-', "_")
}

/// One static per implemented extra target whose archives were
/// `published`, and `EXTRA_IMAGES`, the list of them by triple; every
/// triple comes from the target table. A planned target's archives
/// (built to test its runtime ahead of its code generator) get no image.
fn extra_images(published: &std::collections::BTreeSet<String>) -> String {
    use torajs_target::{Status, TABLE};
    for p in published {
        assert!(
            TABLE.iter().any(|s| suffix(s.triple) == *p),
            "build.rs: runtime archives published for `{p}`, not a target in the table"
        );
    }
    let rows: Vec<_> = TABLE
        .iter()
        .filter(|s| s.status == Status::Implemented && published.contains(&suffix(s.triple)))
        .collect();
    let mut src = String::new();
    for s in &rows {
        src += &format!(
            "static TORAJS_RUNTIME_IMAGE_{}: &[u8] = torajs_runtime_image::runtime_staticlib_envs!(\n    \
             target = {:?};\n    torajs_rtlinked_macro::runtime_image\n);\n",
            suffix(s.triple),
            s.triple
        );
    }
    src += "\n/// Every extra target's triple and runtime image.\n\
            static EXTRA_IMAGES: &[(&str, &[u8])] = &[\n";
    for s in &rows {
        src += &format!(
            "    ({:?}, TORAJS_RUNTIME_IMAGE_{}),\n",
            s.triple,
            suffix(s.triple)
        );
    }
    src += "];\n";
    // an (instruction set, format) pair no carried image uses is never
    // linked: its arm in `cmd_build` folds away, and with it that
    // format's linker and that instruction set's code generator. Judged
    // per pair, so a Windows image does not pull in the x86-64 Mach-O
    // arm, nor an x86-64 ELF image the arm64 ELF one
    use torajs_target::{Format, Isa};
    let host_isa = match std::env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => Some(Isa::Aarch64),
        "x86_64" => Some(Isa::X86_64),
        _ => None,
    };
    let host_format = match std::env::var("CARGO_CFG_TARGET_OS").unwrap().as_str() {
        "macos" => Some(Format::MachO),
        "linux" => Some(Format::Elf64),
        "windows" => Some(Format::Pe),
        _ => None,
    };
    for (name, isa, format) in [
        ("AARCH64_ELF64", Isa::Aarch64, Format::Elf64),
        ("X86_64_ELF64", Isa::X86_64, Format::Elf64),
        ("X86_64_MACHO", Isa::X86_64, Format::MachO),
        ("X86_64_PE", Isa::X86_64, Format::Pe),
    ] {
        let carried = (host_isa == Some(isa) && host_format == Some(format))
            || rows.iter().any(|s| s.isa == isa && s.format == format);
        src += &format!(
            "\n/// Some image this tr carries is for {isa:?} as {format:?}.\n\
             pub(crate) const CARRIES_{name}: bool = {carried};\n"
        );
    }
    src
}

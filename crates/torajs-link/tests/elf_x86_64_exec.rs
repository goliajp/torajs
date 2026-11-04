//! A hand-written x86-64 `main` linked against the x86-64 runtime
//! archives into a static Linux executable, then run. The archives are
//! the `x86_64-unknown-linux-musl` runtime staticlibs a release build
//! with that extra target writes; `TORAJS_X86_RUNTIME_DIR` names the
//! directory holding them, so the tests are ignored by default:
//!
//! ```text
//! TORAJS_X86_RUNTIME_DIR=target/x86_64-unknown-linux-musl/release \
//!   cargo nextest run -p torajs-link --test elf_x86_64_exec --run-ignored all
//! ```

#![cfg(all(target_arch = "x86_64", target_os = "linux"))]

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Output};

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_link::LinkConfig;
use torajs_link::elf::link::link_elf;
use torajs_link::elf::read::image::build_elf_image;
use torajs_link::format::{Elf64, ElfMachine};
use torajs_link::resolve::SymTable;
use torajs_x86::{
    Cond, Gpr, Insn, Mem, call_rel32, cmp_rm, lea_rm, mov32_ri, mov32_rr, patch_rel32, pop_r,
    push_r, ret, setcc8_r, xor32_rr,
};

/// The runtime archives in link search order: the order
/// `runtime_staticlib_envs!` names them in.
fn runtime_image() -> Vec<u8> {
    let dir = PathBuf::from(
        std::env::var_os("TORAJS_X86_RUNTIME_DIR").expect("TORAJS_X86_RUNTIME_DIR is set"),
    );
    let macro_src =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../torajs-runtime-image/src/lib.rs");
    let src = std::fs::read_to_string(macro_src).unwrap();
    let archives: Vec<Vec<u8>> = src
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"TORAJS_"))
        .filter_map(|l| l.strip_suffix("_STATICLIB_PATH\","))
        .map(|name| {
            let path = dir.join(format!("libtorajs_{}.a", name.to_lowercase()));
            std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        })
        .collect();
    assert!(archives.len() > 30, "{} runtime archives", archives.len());
    let refs: Vec<&[u8]> = archives.iter().map(Vec::as_slice).collect();
    build_elf_image(&refs).unwrap()
}

/// `insns` as one function, each `call rel32` to the extern named
/// beside it.
fn main_fn(insns: &[(Insn, Option<&str>)]) -> CompiledFunction {
    let mut bytes = Vec::new();
    let mut relocs = Vec::new();
    for (i, callee) in insns {
        if let Some(name) = callee {
            relocs.push(Reloc {
                byte_offset: (bytes.len() + usize::from(i.rel32_at().unwrap())) as u32,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern((*name).into()),
                },
            });
        }
        bytes.extend_from_slice(i.as_bytes());
    }
    CompiledFunction {
        name: "main".into(),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: true,
    }
}

/// `main` linked and run.
fn run(main: CompiledFunction, tag: &str) -> Output {
    let cfg = LinkConfig {
        format: Elf64 {
            machine: ElfMachine::X86_64,
        },
        funcs: vec![main],
        user_loops: Default::default(),
        entry: "main".into(),
        sym_table: SymTable::new(),
        codesign_ident: "tora".into(),
        dead_strip: true,
        strip_member_symbols: false,
        elidable_sites: Vec::new(),
        guarded_stubs: Vec::new(),
        image: runtime_image().into(),
        strings: Vec::new(),
        data_globals: Vec::new(),
        vtable_globals: Vec::new(),
        class_layouts: Vec::new(),
        force_emit_class_layouts_globals: false,
        fn_name_globals: Vec::new(),
        force_emit_fn_name_globals: false,
        class_names: Vec::new(),
        force_emit_class_names_globals: false,
        baked_regex_entries: Vec::new(),
    };
    let exe = link_elf(cfg).unwrap_or_else(|e| panic!("link: {e}"));
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("elf-x86-{tag}"));
    std::fs::write(&path, exe).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    Command::new(&path).output().unwrap()
}

/// The exit status and stdout of `out`.
fn status_stdout(out: Output) -> (i32, Vec<u8>) {
    (out.status.code().expect("exited"), out.stdout)
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn main_returning_42_exits_42() {
    // mov eax, 42; ret
    let main = main_fn(&[(mov32_ri(Gpr::Rax, 42), None), (ret(), None)]);
    assert_eq!(status_stdout(run(main, "ret42")), (42, Vec::new()));
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn main_writing_through_the_runtime_buffer_prints_and_exits() {
    let putc = Some("__torajs_io_putc_stdout");
    let main = main_fn(&[
        (push_r(Gpr::Rbx), None),
        (mov32_ri(Gpr::Rdi, u32::from(b'h')), None),
        (call_rel32(), putc),
        (mov32_ri(Gpr::Rdi, u32::from(b'i')), None),
        (call_rel32(), putc),
        (mov32_ri(Gpr::Rdi, u32::from(b'\n')), None),
        (call_rel32(), putc),
        (call_rel32(), Some("__torajs_io_flush")),
        (mov32_ri(Gpr::Rax, 7), None),
        (pop_r(Gpr::Rbx), None),
        (ret(), None),
    ]);
    assert_eq!(status_stdout(run(main, "putc")), (7, b"hi\n".to_vec()));
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn the_thread_pointer_points_at_itself() {
    // xor ecx, ecx; cmp rax, [rax]; sete cl; mov eax, ecx; ret
    let mut main = main_fn(&[
        (xor32_rr(Gpr::Rcx, Gpr::Rcx), None),
        (cmp_rm(Gpr::Rax, Mem::base(Gpr::Rax)), None),
        (setcc8_r(Cond::E, Gpr::Rcx), None),
        (mov32_rr(Gpr::Rax, Gpr::Rcx), None),
        (ret(), None),
    ]);
    // mov rax, QWORD PTR fs:0x0
    let fs0 = [0x64, 0x48, 0x8b, 0x04, 0x25, 0x00, 0x00, 0x00, 0x00];
    main.bytes.splice(0..0, fs0);
    assert_eq!(status_stdout(run(main, "fs0")), (1, Vec::new()));
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn a_runtime_panic_reports_and_walks_the_frames_to_the_stack_top() {
    // push rbx; lea rdi, [rip + "boom"]; call __torajs_panic; "boom\0"
    let lea = lea_rm(Gpr::Rdi, Mem::rip(0));
    let mut main = main_fn(&[
        (push_r(Gpr::Rbx), None),
        (lea, None),
        (call_rel32(), Some("__torajs_panic")),
    ]);
    let text = main.bytes.len();
    main.bytes.extend_from_slice(b"boom\0");
    patch_rel32(
        &mut main.bytes,
        1 + usize::from(lea.rel32_at().unwrap()),
        text,
    );
    let out = run(main, "panic");
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.starts_with("boom\nbacktrace:\n"), "{err}");
}

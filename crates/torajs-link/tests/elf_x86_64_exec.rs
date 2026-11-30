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
//!
//! A test that needs Rust code beside the runtime compiles it with
//! `rustc` against the std those archives were built with, from the
//! directory's `deps/`.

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

fn runtime_dir() -> PathBuf {
    PathBuf::from(
        std::env::var_os("TORAJS_X86_RUNTIME_DIR").expect("TORAJS_X86_RUNTIME_DIR is set"),
    )
}

/// The runtime archives in link search order: the order
/// `runtime_staticlib_envs!` names them in, then `extra`.
fn runtime_image(extra: &[Vec<u8>]) -> Vec<u8> {
    let dir = runtime_dir();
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
    let refs: Vec<&[u8]> = archives.iter().chain(extra).map(Vec::as_slice).collect();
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
    run_with(main, tag, &[])
}

/// `main` linked with the runtime and the `extra` archives, and run.
fn run_with(main: CompiledFunction, tag: &str, extra: &[Vec<u8>]) -> Output {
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
        image: runtime_image(extra).into(),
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

/// `src` compiled for the runtime's target against the runtime's own
/// std, as a one-member archive. `tag` names the crate and its files, so
/// tests running at once need distinct tags.
fn rust_archive(src: &str, tag: &str) -> Vec<u8> {
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let src_path = tmp.join(format!("{tag}.rs"));
    let obj = tmp.join(format!("{tag}.o"));
    std::fs::write(&src_path, src).unwrap();
    // the flags release-build.sh gives the x86-64 musl runtime; an empty
    // sysroot makes the deps directory's std the only one
    let sysroot = tmp.join("empty-sysroot");
    std::fs::create_dir_all(&sysroot).unwrap();
    let out = Command::new("rustc")
        .args(["--edition", "2024", "--crate-type", "lib", "--emit", "obj"])
        .args(["--target", "x86_64-unknown-linux-musl", "--crate-name", tag])
        .args([
            "-C",
            "opt-level=3",
            "-C",
            "panic=abort",
            "-C",
            "codegen-units=1",
        ])
        .args(["-C", "force-frame-pointers=yes"])
        .args([
            "-Z",
            "tls-model=local-exec",
            "-Z",
            "relax-elf-relocations=yes",
        ])
        .arg("--sysroot")
        .arg(&sysroot)
        .arg("-L")
        .arg(runtime_dir().join("deps"))
        .arg("-o")
        .arg(&obj)
        .arg(&src_path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "rustc: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let data = std::fs::read(&obj).unwrap();
    let mut ar = b"!<arch>\n".to_vec();
    let header = format!(
        "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
        "probe.o/",
        0,
        0,
        0,
        644,
        data.len()
    );
    ar.extend_from_slice(header.as_bytes());
    ar.extend_from_slice(&data);
    if data.len() % 2 == 1 {
        ar.push(b'\n');
    }
    ar
}

/// Two `thread_local!` values whose drops print, then `body`, then the
/// thread's exit destructors when `entry` is passed non-zero, then
/// `after`.
const TLS_DROP_PROBE: &str = r#"
unsafe extern "C" {
    fn write(fd: i32, buf: *const u8, n: usize) -> isize;
    fn __torajs_thread_exit_dtors();
}

fn say(s: &[u8]) {
    unsafe { write(1, s.as_ptr(), s.len()) };
}

struct P(&'static [u8]);

impl Drop for P {
    fn drop(&mut self) {
        say(self.0);
    }
}

thread_local! {
    static A: P = const { P(b"drop A\n") };
    static B: P = const { P(b"drop B\n") };
}

#[unsafe(no_mangle)]
pub extern "C" fn tls_drop_probe(exit_dtors: i32) -> i32 {
    A.with(|_| ());
    B.with(|_| ());
    say(b"body\n");
    if exit_dtors != 0 {
        unsafe { __torajs_thread_exit_dtors() };
    }
    say(b"after\n");
    0
}
"#;

/// The probe's stdout, its exit destructors run or not.
fn tls_drop_probe(exit_dtors: bool) -> (i32, Vec<u8>) {
    let tag = if exit_dtors { "tls_drop" } else { "tls_nodrop" };
    let probe = rust_archive(TLS_DROP_PROBE, tag);
    // push rbx; mov edi, exit_dtors; call tls_drop_probe; pop rbx; ret
    let main = main_fn(&[
        (push_r(Gpr::Rbx), None),
        (mov32_ri(Gpr::Rdi, u32::from(exit_dtors)), None),
        (call_rel32(), Some("tls_drop_probe")),
        (pop_r(Gpr::Rbx), None),
        (ret(), None),
    ]);
    status_stdout(run_with(main, tag, &[probe]))
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn a_threads_exit_runs_its_thread_local_drops_last_registered_first() {
    assert_eq!(
        tls_drop_probe(true),
        (0, b"body\ndrop B\ndrop A\nafter\n".to_vec())
    );
}

#[test]
#[ignore = "needs TORAJS_X86_RUNTIME_DIR"]
fn without_a_threads_exit_no_thread_local_drop_runs() {
    // the process exit runs none
    assert_eq!(tls_drop_probe(false), (0, b"body\nafter\n".to_vec()));
}

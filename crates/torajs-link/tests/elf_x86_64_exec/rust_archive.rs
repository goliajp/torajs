use std::path::PathBuf;
use std::process::Command;

use super::runtime_dir;

/// `src` compiled for the runtime's target against the runtime's own
/// std, as a one-member archive. `tag` names the crate and its files, so
/// tests running at once need distinct tags.
pub(super) fn rust_archive(src: &str, tag: &str) -> Vec<u8> {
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

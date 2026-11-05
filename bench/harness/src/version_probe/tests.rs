use super::*;
use crate::testdir::TempDir;
use std::os::unix::fs::PermissionsExt;

// a plain split: `split_cmd` resolves a bare program on the real PATH,
// which these tests replace with their own
fn parts(s: &str) -> Vec<String> {
    s.split_whitespace().map(String::from).collect()
}

/// A version command that is a script of its own: rewriting it is what
/// an upgrade of the comparator looks like to the probe.
fn script(dir: &Path, version: &str) -> PathBuf {
    let p = dir.join("ver.sh");
    let tmp = dir.join("ver.sh.tmp");
    std::fs::write(&tmp, format!("#!/bin/sh\necho {version}\n")).unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&tmp, &p).unwrap();
    p
}

fn runner(detect: String) -> Runner {
    Runner {
        name: "cp".into(),
        detect,
        src_filename: "main.c".into(),
        compile: None,
        run: "{out}".into(),
        phases_env: None,
        cache: false,
    }
}

#[test]
fn an_unchanged_binary_is_not_asked_again() {
    let t = TempDir::new("probe-same");
    let bin = script(&t.0, "cp-1.0");
    let log = t.0.join("log");
    // the command appends to `log` each time it runs
    std::fs::write(
        &bin,
        format!("#!/bin/sh\necho x >> {}\necho cp-1.0\n", log.display()),
    )
    .unwrap();
    let r = runner(bin.to_string_lossy().to_string());
    let p = VersionProbe::default();
    for _ in 0..3 {
        assert_eq!(p.detect(&r, &t.0).as_deref(), Some("cp-1.0"));
    }
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "x\n");
}

#[test]
fn a_replaced_binary_is_asked_again() {
    let t = TempDir::new("probe-moved");
    let bin = script(&t.0, "cp-1.0");
    let r = runner(bin.to_string_lossy().to_string());
    let p = VersionProbe::default();
    assert_eq!(p.detect(&r, &t.0).as_deref(), Some("cp-1.0"));
    script(&t.0, "cp-2.0");
    assert_eq!(p.detect(&r, &t.0).as_deref(), Some("cp-2.0"));
}

#[test]
fn a_failed_command_is_asked_again() {
    let t = TempDir::new("probe-fail");
    let file = t.0.join("version");
    let r = runner(format!("/bin/cat {}", file.display()));
    let p = VersionProbe::default();
    assert_eq!(p.detect(&r, &t.0), None);
    std::fs::write(&file, "cp-1.0\n").unwrap();
    assert_eq!(p.detect(&r, &t.0).as_deref(), Some("cp-1.0"));
}

#[test]
fn a_bare_program_is_found_on_the_path() {
    let t = TempDir::new("probe-path");
    let (a, b) = (t.0.join("a"), t.0.join("b"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    // execvp passes over a file it cannot execute
    std::fs::write(a.join("bun"), "").unwrap();
    std::fs::write(b.join("bun"), "").unwrap();
    std::fs::set_permissions(b.join("bun"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let path = std::env::join_paths([&a, &b]).unwrap();
    assert_eq!(
        resolve(&parts("bun --version"), Some(&path), None),
        Some(b.join("bun"))
    );
    assert_eq!(resolve(&parts("deno --version"), Some(&path), None), None);
    assert_eq!(
        resolve(&parts("/opt/x/go version"), None, None),
        Some(PathBuf::from("/opt/x/go"))
    );
}

#[test]
fn rustup_run_resolves_to_the_toolchain_tool() {
    let t = TempDir::new("probe-rustup");
    let home = t.0.join("rustup");
    let bin = home.join("toolchains/stable-aarch64-apple-darwin/bin");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("rustc"), "").unwrap();
    std::fs::create_dir_all(home.join("toolchains/nightly-aarch64-apple-darwin/bin")).unwrap();
    let cmd = parts("/usr/bin/rustup run stable rustc --version");
    assert_eq!(resolve(&cmd, None, Some(&home)), Some(bin.join("rustc")));

    let missing_tool = parts("/usr/bin/rustup run stable cargo --version");
    assert_eq!(resolve(&missing_tool, None, Some(&home)), None);
    let not_run = parts("/usr/bin/rustup --version");
    assert_eq!(resolve(&not_run, None, Some(&home)), None);

    // two toolchains match the name: which one runs is rustup's call
    std::fs::create_dir_all(home.join("toolchains/stable-x86_64-apple-darwin/bin")).unwrap();
    assert_eq!(resolve(&cmd, None, Some(&home)), None);
}

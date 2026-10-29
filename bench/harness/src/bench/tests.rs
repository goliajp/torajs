use super::*;
use crate::testdir::TempDir;
use std::os::unix::fs::PermissionsExt;

const SCRIPT: &str = "#!/bin/sh\necho hi\n";

/// A runner whose "compiler" copies the source (a shell script) to the
/// output, so the artifact runs and prints what the case expects.
fn script_runner(cache: bool) -> Runner {
    Runner {
        name: "cp".into(),
        detect: "/bin/echo cp-1.0".into(),
        src_filename: "main.c".into(),
        compile: Some("/bin/cp {src} {out}".into()),
        run: "{out}".into(),
        phases_env: None,
        cache,
    }
}

fn script_case(dir: &Path) -> Case {
    let src = dir.join("main.c");
    std::fs::write(&src, SCRIPT).unwrap();
    std::fs::set_permissions(&src, std::fs::Permissions::from_mode(0o755)).unwrap();
    Case {
        name: "k".into(),
        dir: dir.to_path_buf(),
        expected_stdout: "hi\n".into(),
        run_warmup: 0,
        run_runs: 1,
        compile_warmup: 0,
        compile_runs: 1,
        tolerance: 0,
        args: Vec::new(),
    }
}

/// `{out}` as it stands before the cell runs, with a hard link kept to
/// it: a copy that writes into the old file shows up through the link.
fn stale_out(work: &Path, keep: &Path) -> std::path::PathBuf {
    let out = work.join(out_name("k", "cp"));
    std::fs::write(&out, "stale").unwrap();
    std::fs::hard_link(&out, keep).unwrap();
    out
}

#[test]
fn replace_with_copy_makes_a_new_file() {
    let t = TempDir::new("replace");
    let from = t.0.join("from");
    std::fs::write(&from, "new").unwrap();
    let to = t.0.join("to");
    replace_with_copy(&from, &to).unwrap();
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");

    let keep = t.0.join("keep");
    std::fs::write(&to, "old").unwrap();
    std::fs::hard_link(&to, &keep).unwrap();
    replace_with_copy(&from, &to).unwrap();
    assert_eq!(std::fs::read_to_string(&to).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "old");
}

/// A busy probe redoes a pass-1 cell whose `{out}` already exists and
/// just ran; the cached artifact goes to a new file, not into that one.
#[test]
fn a_redone_cell_takes_the_cached_artifact_into_a_new_file() {
    let t = TempDir::new("redo-hit");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache.store(&key, &c.dir.join("main.c"), 4.0).unwrap();
    let keep = t.0.join("keep");
    let out = stale_out(&t.0, &keep);

    let o = run_one(&c, &r, &t.0, &t.0, None, 1, Some(&cache)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(o.cached);
    assert_eq!(o.compile_ms, Some(4.0));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), SCRIPT);
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "stale");
}

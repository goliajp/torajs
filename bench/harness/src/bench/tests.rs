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
    cache
        .store("cell", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();
    let keep = t.0.join("keep");
    let out = stale_out(&t.0, &keep);

    let o = run_one(&c, &r, &t.0, &t.0, None, 1, Some(&cache)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(o.cached);
    assert_eq!(o.compile_ms, Some(4.0));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), SCRIPT);
    assert_eq!(std::fs::read_to_string(&keep).unwrap(), "stale");
}

/// Pass 1's artifact at `{out}`: runs like the source, differs in bytes.
fn pass1_out(work: &Path) -> std::path::PathBuf {
    let out = work.join(out_name("k", "cp"));
    std::fs::write(&out, format!("{SCRIPT}# pass 1\n")).unwrap();
    std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755)).unwrap();
    out
}

/// tr and bun are not cached: passes 2+ build `{out}` again, so a link
/// that differs between passes still reaches the cross-pass digest check.
#[test]
fn an_uncached_runner_builds_again_on_later_passes() {
    let t = TempDir::new("pass2-uncached");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(false), script_case(&t.0));
    let out = pass1_out(&t.0);

    let o = run_one(&c, &r, &t.0, &t.0, Some(5.0), 2, Some(&cache)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(!o.cached);
    assert_eq!(o.compile_ms, Some(5.0));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), SCRIPT);
    assert_eq!(
        o.artifact_sha256.as_deref(),
        Some(crate::artifact_cache::sha256_hex(SCRIPT.as_bytes()).as_str())
    );
    assert!(!cache.dir().exists(), "an uncached runner stores nothing");
}

#[test]
fn a_cached_comparator_keeps_pass_1_artifact() {
    let t = TempDir::new("pass2-cached");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let out = pass1_out(&t.0);
    let before = std::fs::read_to_string(&out).unwrap();

    let o = run_one(&c, &r, &t.0, &t.0, Some(5.0), 2, Some(&cache)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert_eq!(o.compile_ms, Some(5.0));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), before);
}

fn named_script_case(root: &Path, name: &str) -> Case {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    Case {
        name: name.into(),
        ..script_case(&dir)
    }
}

/// The spot check reads the file of one entry per runner; an entry it
/// passed over whose file changed after it was stored must not give a
/// cached row. The row compiles, says why, and stores a fresh entry.
#[test]
fn an_unchecked_entry_whose_file_changed_is_not_taken() {
    let t = TempDir::new("unchecked");
    let r = script_runner(true);
    let cases = [named_script_case(&t.0, "a"), named_script_case(&t.0, "b")];
    let key = |c: &Case| CellKey::of(&r, c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    let altered = format!("{SCRIPT}# altered\n");
    let sha = |s: &str| crate::artifact_cache::sha256_hex(s.as_bytes());
    for seed in 0..16 {
        let cache = Cache::new(t.0.join(format!("cache-{seed}")));
        for c in &cases {
            let cell = crate::artifact_cache::cell_name(&c.name, &r.name);
            cache
                .store(&cell, &key(c), &c.dir.join("main.c"), 4.0)
                .unwrap();
        }
        let bin = cache.lookup(&key(&cases[1])).unwrap().bin;
        std::fs::write(&bin, &altered).unwrap();
        let rec =
            crate::artifact_cache::prepare(&cache, &cases, std::slice::from_ref(&r), &t.0, seed)
                .unwrap();
        if format!("{:?}", rec.runners[0].check) != r#"Match { cell: "a × cp" }"# {
            continue;
        }
        let work = t.0.join(format!("work-{seed}"));
        std::fs::create_dir_all(&work).unwrap();

        let o = run_one(&cases[1], &r, &work, &t.0, None, 1, Some(&cache)).unwrap();
        assert_eq!(o.status, Status::Ok, "{:?}", o.error);
        assert!(!o.cached);
        assert_eq!(
            o.cache_rejected,
            Some(CacheRejected {
                recorded: sha(SCRIPT),
                copied: Some(sha(&altered)),
            })
        );
        assert_eq!(o.artifact_sha256, Some(sha(SCRIPT)));
        let fresh = cache
            .lookup(&key(&cases[1]))
            .expect("the compile stores again");
        assert_eq!(std::fs::read_to_string(&fresh.bin).unwrap(), SCRIPT);
        return;
    }
    panic!("no seed in 0..16 checked the other entry");
}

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

/// The cache as `run_one` gets it after the run's check of `c` × `r`.
fn checked<'a>(cache: &'a Cache, c: &Case, r: &Runner, ws: &Path) -> Checked<'a> {
    let cases = std::slice::from_ref(c);
    crate::artifact_cache::prepare(cache, cases, std::slice::from_ref(r), ws, 0)
        .unwrap()
        .0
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

    let o = run_one(
        &c,
        &r,
        &t.0,
        &t.0,
        None,
        1,
        Some(&checked(&cache, &c, &r, &t.0)),
    )
    .unwrap();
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

    let ch = checked(&cache, &c, &r, &t.0);
    let o = run_one(&c, &r, &t.0, &t.0, Some(5.0), 2, Some(&ch)).unwrap();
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

    let ch = checked(&cache, &c, &r, &t.0);
    let o = run_one(&c, &r, &t.0, &t.0, Some(5.0), 2, Some(&ch)).unwrap();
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
        let (ch, rec) =
            crate::artifact_cache::prepare(&cache, &cases, std::slice::from_ref(&r), &t.0, seed)
                .unwrap();
        if format!("{:?}", rec.runners[0].check) != r#"Match { cell: "a × cp" }"# {
            continue;
        }
        let work = t.0.join(format!("work-{seed}"));
        std::fs::create_dir_all(&work).unwrap();

        let o = run_one(&cases[1], &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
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

/// A runner whose version command failed while the cache was checked
/// stays out of the cache for the run, even when it answers later: its
/// entries were neither evicted nor spot-checked.
#[test]
fn a_runner_the_check_did_not_cover_never_takes_an_entry() {
    let t = TempDir::new("undetected");
    let cache = Cache::new(t.0.join("cache"));
    let version = t.0.join("version");
    let r = Runner {
        detect: format!("/bin/cat {}", version.display()),
        ..script_runner(true)
    };
    let c = script_case(&t.0);
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache
        .store("k × cp", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();

    let (ch, rec) = crate::artifact_cache::prepare(
        &cache,
        std::slice::from_ref(&c),
        std::slice::from_ref(&r),
        &t.0,
        0,
    )
    .unwrap();
    assert_eq!(format!("{:?}", rec.runners[0].check), "NotDetected");
    assert_eq!(ch.version("cp"), None);

    std::fs::write(&version, "cp-1.0\n").unwrap();
    let o = run_one(&c, &r, &t.0, &t.0, Some(5.0), 2, Some(&ch)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(!o.cached);
    assert_eq!(o.runtime_version.as_deref(), Some("cp-1.0"));
}

/// A version command whose binary is unchanged since the check is not
/// asked again: the row keeps the version the check keyed it by.
#[test]
fn a_checked_runner_with_the_same_binary_is_not_asked_again() {
    let t = TempDir::new("redetect");
    let cache = Cache::new(t.0.join("cache"));
    let version = t.0.join("version");
    std::fs::write(&version, "cp-1.0\n").unwrap();
    let r = Runner {
        detect: format!("/bin/cat {}", version.display()),
        ..script_runner(true)
    };
    let c = script_case(&t.0);
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache
        .store("k × cp", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();
    let ch = checked(&cache, &c, &r, &t.0);

    // `/bin/cat` did not change, so the command, failing now, is not run
    std::fs::remove_file(&version).unwrap();
    let o = run_one(&c, &r, &t.0, &t.0, None, 1, Some(&ch)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(o.cached);
    assert_eq!(o.runtime_version.as_deref(), Some("cp-1.0"));
    assert_eq!(o.version_at_check, None);
}

/// A version script put in place by rename, as an upgrade replaces a
/// binary.
fn version_script(dir: &Path, version: &str) -> std::path::PathBuf {
    let p = dir.join("ver.sh");
    let tmp = dir.join("ver.sh.tmp");
    std::fs::write(&tmp, format!("#!/bin/sh\necho {version}\n")).unwrap();
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::rename(&tmp, &p).unwrap();
    p
}

/// A comparator upgraded after the check: the row carries the version
/// that built it, and the cell neither takes the entry stored under the
/// old version nor stores one under the new.
#[test]
fn a_version_that_moved_during_the_run_bypasses_the_cache() {
    let t = TempDir::new("moved");
    let cache = Cache::new(t.0.join("cache"));
    let r = Runner {
        detect: version_script(&t.0, "cp-1.0").to_string_lossy().to_string(),
        ..script_runner(true)
    };
    let c = script_case(&t.0);
    let src = c.dir.join("main.c");
    let old = CellKey::of(&r, &c, &src, &t.0, "cp-1.0").unwrap();
    cache.store("k × cp", &old, &src, 4.0).unwrap();
    let (ch, mut rec) = crate::artifact_cache::prepare(
        &cache,
        std::slice::from_ref(&c),
        std::slice::from_ref(&r),
        &t.0,
        0,
    )
    .unwrap();
    assert_eq!(
        format!("{:?}", rec.runners[0].check),
        r#"Match { cell: "k × cp" }"#
    );

    version_script(&t.0, "cp-2.0");
    let work = t.0.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let o = run_one(&c, &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(!o.cached);
    assert_eq!(o.cache_rejected, None);
    assert_eq!(o.runtime_version.as_deref(), Some("cp-2.0"));
    assert_eq!(o.version_at_check.as_deref(), Some("cp-1.0"));
    assert_ne!(o.compile_ms, Some(4.0), "compile_ms is this run's");
    let out = work.join(out_name("k", "cp"));
    assert_eq!(std::fs::read_to_string(out).unwrap(), SCRIPT);

    let new = CellKey::of(&r, &c, &src, &t.0, "cp-2.0").unwrap();
    assert!(cache.lookup(&new).is_none(), "nothing stored under cp-2.0");
    let kept = cache
        .lookup(&old)
        .expect("the cp-1.0 entry is left as it was");
    assert_eq!(kept.compile_ms, 4.0);

    rec.count_rows(std::slice::from_ref(&o));
    assert_eq!((rec.hits, rec.rejected_hits, rec.version_moved), (0, 0, 1));
}

/// A redo after a rejected hit takes the entry the first try stored: the
/// row is cached and rejected at once, and counts as rejected only.
#[test]
fn hits_and_rejected_hits_do_not_overlap() {
    let t = TempDir::new("count");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let (_, mut rec) = crate::artifact_cache::prepare(
        &cache,
        std::slice::from_ref(&c),
        std::slice::from_ref(&r),
        &t.0,
        0,
    )
    .unwrap();
    let rejected = CacheRejected {
        recorded: "a".into(),
        copied: None,
    };
    let row = |cached, rejected: Option<CacheRejected>| RunOutcome {
        cached,
        cache_rejected: rejected,
        ..RunOutcome::new("k", "cp")
    };
    let rows = [
        row(true, None),
        row(true, Some(rejected.clone())),
        row(false, Some(rejected)),
        row(false, None),
    ];
    rec.count_rows(&rows);
    assert_eq!((rec.hits, rec.rejected_hits), (1, 2));
}

/// An entry whose file cannot be copied is rejected and the cell
/// compiles; the run goes on.
#[test]
fn an_entry_that_cannot_be_copied_is_rejected() {
    let t = TempDir::new("copy-hit");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache
        .store("k × cp", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();
    let ch = checked(&cache, &c, &r, &t.0);
    let bin = cache.lookup(&key).unwrap().bin;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(std::fs::read(&bin).is_err(), "the test runs as a user");

    let work = t.0.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let o = run_one(&c, &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(!o.cached);
    let recorded = crate::artifact_cache::sha256_hex(SCRIPT.as_bytes());
    assert_eq!(
        o.cache_rejected,
        Some(CacheRejected {
            recorded,
            copied: None,
        })
    );
    let fresh = cache.lookup(&key).expect("the compile stores again");
    assert_eq!(std::fs::read_to_string(fresh.bin).unwrap(), SCRIPT);
}

/// A compiled artifact that cannot be copied to `{out}` fails its row;
/// the run goes on.
#[test]
fn a_build_that_cannot_reach_out_fails_its_row() {
    let t = TempDir::new("copy-build");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let ch = checked(&cache, &c, &r, &t.0);
    let work = t.0.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o555)).unwrap();
    assert!(
        std::fs::write(work.join("probe"), "").is_err(),
        "the test runs as a user"
    );

    let o = run_one(&c, &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status, Status::Failed);
    let error = o.error.unwrap();
    assert!(error.starts_with("copying "), "{error}");
}

/// A good entry whose artifact cannot be written to `{out}` fails the
/// row like a compiled one would; the entry stays and is not counted as
/// rejected.
#[test]
fn a_hit_that_cannot_reach_out_fails_its_row_and_keeps_the_entry() {
    let t = TempDir::new("copy-hit-out");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache
        .store("k × cp", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();
    let ch = checked(&cache, &c, &r, &t.0);
    let work = t.0.join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o555)).unwrap();
    assert!(
        std::fs::write(work.join("probe"), "").is_err(),
        "the test runs as a user"
    );

    let o = run_one(&c, &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
    std::fs::set_permissions(&work, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(o.status, Status::Failed);
    assert!(!o.cached);
    assert_eq!(o.cache_rejected, None);
    let error = o.error.unwrap();
    assert!(error.starts_with("writing "), "{error}");
    let kept = cache.lookup(&key).expect("the entry is kept");
    assert_eq!(std::fs::read_to_string(kept.bin).unwrap(), SCRIPT);
}

/// A taken hit's `{out}` keeps the entry's permission bits whatever the
/// umask, so it runs.
#[test]
fn a_taken_hit_keeps_the_entry_mode() {
    let t = TempDir::new("hit-mode");
    let cache = Cache::new(t.0.join("cache"));
    let (r, c) = (script_runner(true), script_case(&t.0));
    let key = CellKey::of(&r, &c, &c.dir.join("main.c"), &t.0, "cp-1.0").unwrap();
    cache
        .store("k × cp", &key, &c.dir.join("main.c"), 4.0)
        .unwrap();
    let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
    let entry_mode = mode(&cache.lookup(&key).unwrap().bin);
    let ch = checked(&cache, &c, &r, &t.0);
    let work = t.0.join("work");
    std::fs::create_dir_all(&work).unwrap();

    let o = run_one(&c, &r, &work, &t.0, None, 1, Some(&ch)).unwrap();
    assert_eq!(o.status, Status::Ok, "{:?}", o.error);
    assert!(o.cached);
    assert_eq!(mode(&work.join(out_name("k", "cp"))), entry_mode);
}

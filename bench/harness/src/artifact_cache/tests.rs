use super::check::Check;
use super::*;
use crate::testdir::TempDir;

/// A runner whose "compiler" copies the source to the output, so the
/// artifact's digest is the source's.
fn copy_runner(cache: bool) -> Runner {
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

fn case_in(dir: &Path, src: &str) -> Case {
    std::fs::write(dir.join("main.c"), src).unwrap();
    Case {
        name: "k".into(),
        dir: dir.to_path_buf(),
        expected_stdout: String::new(),
        run_warmup: 0,
        run_runs: 1,
        compile_warmup: 0,
        compile_runs: 1,
        tolerance: 0,
        args: Vec::new(),
    }
}

fn key_for(case: &Case, runner: &Runner, ws: &Path) -> CellKey {
    let src = case.dir.join("main.c");
    CellKey::of(runner, case, &src, ws, "cp-1.0").unwrap()
}

#[test]
fn key_changes_with_each_input_and_only_then() {
    let t = TempDir::new("key");
    let r = copy_runner(true);
    let c = case_in(&t.0, "int main(){}");
    let k = key_for(&c, &r, &t.0);
    assert_eq!(k.digest(), key_for(&c, &r, &t.0).digest());
    assert_eq!(k.digest().len(), 64);
    assert!(k.cmd.contains("{out}"), "output path stays out of the key");

    let other_version = CellKey {
        version: "cp-1.1".into(),
        ..k.clone()
    };
    let other_cmd = CellKey {
        cmd: format!("{} -O3", k.cmd),
        ..k.clone()
    };
    std::fs::write(c.dir.join("main.c"), "int main(){return 1;}").unwrap();
    let other_src = key_for(&c, &r, &t.0);
    for o in [other_version, other_cmd, other_src] {
        assert_ne!(o.digest(), k.digest());
    }
    let src = c.dir.join("main.c");
    assert!(CellKey::of(&copy_runner(false), &c, &src, &t.0, "v").is_none());
}

#[test]
fn miss_then_store_then_hit() {
    let t = TempDir::new("hit");
    let cache = Cache::new(t.0.join("cache"));
    let c = case_in(&t.0, "abc");
    let k = key_for(&c, &copy_runner(true), &t.0);
    assert!(cache.lookup(&k).is_none());

    let art = t.0.join("art");
    std::fs::write(&art, b"binary").unwrap();
    cache.store("k × cp", &k, &art, 12.5).unwrap();
    let hit = cache.lookup(&k).expect("stored entry is found");
    assert_eq!(hit.compile_ms, 12.5);
    assert_eq!(hit.sha256, sha256_hex(b"binary"));
    assert_eq!(std::fs::read(&hit.bin).unwrap(), b"binary");

    let other = CellKey {
        version: "cp-2".into(),
        ..k
    };
    assert!(cache.lookup(&other).is_none());
}

fn named_case(root: &Path, name: &str, src: &str) -> Case {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir).unwrap();
    Case {
        name: name.into(),
        ..case_in(&dir, src)
    }
}

fn store_bytes(cache: &Cache, t: &Path, cell: &str, k: &CellKey, bytes: &str) {
    let art = t.join("art");
    std::fs::write(&art, bytes).unwrap();
    cache.store(cell, k, &art, 1.0).unwrap();
}

fn dir_bytes(entry: &Path) -> u64 {
    std::fs::read_dir(entry)
        .unwrap()
        .map(|f| f.unwrap().metadata().unwrap().len())
        .sum()
}

#[test]
fn spot_check_keeps_a_matching_entry_and_clears_a_stale_one() {
    let t = TempDir::new("check");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let c = case_in(&t.0, "source bytes");
    let k = key_for(&c, &r, &t.0);
    let cases = [c];
    let runners = [r];

    let empty = prepare(&cache, &cases, &runners, &t.0, 7).unwrap().1;
    assert_eq!(empty.entries_found, 0);
    assert_eq!(empty.runners.len(), 1);
    assert_eq!(empty.runners[0].check, Check::NoEntry);

    // an entry equal to what the compiler makes now
    store_bytes(&cache, &t.0, "k × cp", &k, "source bytes");
    let rec = prepare(&cache, &cases, &runners, &t.0, 7).unwrap().1;
    assert_eq!(rec.check_seed, 7);
    assert_eq!(rec.entries_found, 1);
    assert_eq!(
        rec.runners[0].check,
        Check::Match {
            cell: "k × cp".into()
        }
    );
    assert!(cache.lookup(&k).is_some());

    // an entry the compiler no longer makes
    store_bytes(&cache, &t.0, "k × cp", &k, "older bytes");
    let rec = prepare(&cache, &cases, &runners, &t.0, 7).unwrap().1;
    assert_eq!(
        rec.runners[0].check,
        Check::MismatchCleared {
            cell: "k × cp".into(),
            cached: sha256_hex(b"older bytes"),
            on_disk: Some(sha256_hex(b"older bytes")),
            rebuilt: Some(sha256_hex(b"source bytes")),
            cleared: 1,
        }
    );
    assert!(cache.lookup(&k).is_none());

    // an entry whose file changed after it was stored: the recorded digest
    // still matches the rebuild, the bytes a hit would copy do not
    store_bytes(&cache, &t.0, "k × cp", &k, "source bytes");
    let bin = cache.lookup(&k).unwrap().bin;
    std::fs::write(&bin, "source bytes, altered").unwrap();
    let rec = prepare(&cache, &cases, &runners, &t.0, 7).unwrap().1;
    assert_eq!(
        rec.runners[0].check,
        Check::MismatchCleared {
            cell: "k × cp".into(),
            cached: sha256_hex(b"source bytes"),
            on_disk: Some(sha256_hex(b"source bytes, altered")),
            rebuilt: Some(sha256_hex(b"source bytes")),
            cleared: 1,
        }
    );
    assert!(cache.lookup(&k).is_none());
}

/// A compiler that writes its own output path into the artifact, as rustc
/// with `-C lto=fat` does: the spot check has to build at the fixed
/// per-cell path, or a rebuild never matches the cached digest.
#[test]
fn spot_check_builds_at_the_fixed_cell_path() {
    let t = TempDir::new("path");
    let cache = Cache::new(t.0.join("cache"));
    let r = Runner {
        compile: Some(
            r#"/usr/bin/perl -e open(F,">".$ARGV[1]);print{F}$ARGV[1];close(F) {src} {out}"#.into(),
        ),
        ..copy_runner(true)
    };
    let c = case_in(&t.0, "src");
    let k = key_for(&c, &r, &t.0);
    let build = cache
        .build_path(&crate::bench::out_name("k", "cp"))
        .unwrap();
    store_bytes(&cache, &t.0, "k × cp", &k, &build.to_string_lossy());

    let rec = prepare(&cache, &[c], &[r], &t.0, 3).unwrap().1;
    assert!(matches!(rec.runners[0].check, Check::Match { .. }));
    assert_eq!(
        std::fs::read_to_string(&build).unwrap(),
        build.to_string_lossy()
    );
}

/// Inputs outside the key (SDK, linker, toolchain revision) move one
/// toolchain at a time, and the key holds the command line, so a stale
/// runner is caught whichever cell the seed picks and only its own
/// entries go: the other runner's entries still hit.
#[test]
fn a_stale_runner_is_cleared_alone() {
    let t = TempDir::new("each");
    let good = copy_runner(true);
    let stale = Runner {
        name: "cq".into(),
        compile: Some("/bin/cp -f {src} {out}".into()),
        ..copy_runner(true)
    };
    let uncached = Runner {
        name: "cr".into(),
        compile: Some("/usr/bin/false {src} {out}".into()),
        ..copy_runner(false)
    };
    let a = named_case(&t.0, "a", "a bytes");
    let b = named_case(&t.0, "b", "b bytes");
    let runners = [uncached, good, stale];
    let cases = [a, b];
    for seed in 0..8 {
        let cache = Cache::new(t.0.join(format!("cache-{seed}")));
        for c in &cases {
            let src = format!("{} bytes", c.name);
            let cell = |r: &Runner| crate::artifact_cache::cell_name(&c.name, &r.name);
            store_bytes(
                &cache,
                &t.0,
                &cell(&runners[1]),
                &key_for(c, &runners[1], &t.0),
                &src,
            );
            store_bytes(
                &cache,
                &t.0,
                &cell(&runners[2]),
                &key_for(c, &runners[2], &t.0),
                "older",
            );
        }
        let rec = prepare(&cache, &cases, &runners, &t.0, seed).unwrap().1;
        assert_eq!(rec.entries_found, 4);
        assert_eq!(rec.runners.len(), 2, "the uncached runner is not checked");
        assert_eq!(rec.runners[0].runner, "cp");
        assert!(
            matches!(rec.runners[0].check, Check::Match { .. }),
            "seed {seed}"
        );
        match &rec.runners[1].check {
            Check::MismatchCleared {
                cached,
                rebuilt,
                cleared,
                ..
            } => {
                assert_eq!(*cached, sha256_hex(b"older"));
                assert!(rebuilt.is_some());
                assert_eq!(*cleared, 2);
            }
            other => panic!("seed {seed}: {other:?}"),
        }
        for c in &cases {
            assert!(cache.lookup(&key_for(c, &runners[1], &t.0)).is_some());
            assert!(cache.lookup(&key_for(c, &runners[2], &t.0)).is_none());
        }
        let again = prepare(&cache, &cases, &runners, &t.0, seed).unwrap().1;
        assert_eq!(again.entries_found, 2);
        assert!(matches!(again.runners[0].check, Check::Match { .. }));
        assert_eq!(again.runners[1].check, Check::NoEntry);
    }
}

/// Entries of a run's cell under an outgrown key go before the check;
/// the current entry and every entry of a cell outside the run stay.
#[test]
fn eviction_drops_outgrown_keys_of_the_runs_cells_only() {
    let t = TempDir::new("evict");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let a = named_case(&t.0, "a", "a bytes");
    let outside = named_case(&t.0, "z", "z bytes");
    let current = key_for(&a, &r, &t.0);
    store_bytes(&cache, &t.0, "a × cp", &current, "a bytes");

    let old_version = CellKey {
        version: "cp-0.9".into(),
        ..current.clone()
    };
    let old_source = CellKey {
        src_sha256: sha256_hex(b"older source"),
        ..current.clone()
    };
    let old_cmd = CellKey {
        cmd: format!("{} -O1", current.cmd),
        ..current.clone()
    };
    store_bytes(&cache, &t.0, "a × cp", &old_version, "v");
    store_bytes(&cache, &t.0, "a × cp", &old_source, "s");
    store_bytes(&cache, &t.0, "a × cp", &old_cmd, "c");
    // written before entries named their cell: recognised by command line
    let legacy = CellKey {
        version: "cp-0.8".into(),
        ..current.clone()
    };
    store_bytes(&cache, &t.0, "a × cp", &legacy, "l");
    drop_cell(&cache, &legacy);
    // a cell this run does not have, under a key that is not current
    let other = CellKey {
        version: "cp-0.9".into(),
        ..key_for(&outside, &r, &t.0)
    };
    store_bytes(&cache, &t.0, "z × cp", &other, "z");

    let gone = [&old_version, &old_source, &old_cmd, &legacy];
    let bytes: u64 = gone
        .iter()
        .map(|k| dir_bytes(&cache.dir().join(k.digest())))
        .sum();
    let rec = prepare(&cache, std::slice::from_ref(&a), &[r], &t.0, 1)
        .unwrap()
        .1;
    assert_eq!(rec.evicted_entries, 4);
    assert_eq!(rec.evicted_bytes, bytes);
    for k in gone {
        assert!(!cache.dir().join(k.digest()).exists(), "{k:?}");
    }
    assert!(cache.lookup(&current).is_some());
    assert!(cache.lookup(&other).is_some());
    assert!(matches!(rec.runners[0].check, Check::Match { .. }));
}

/// Strips the cell name from an entry, as entries written before it was
/// recorded lack it.
fn drop_cell(cache: &Cache, k: &CellKey) {
    let meta = cache.dir().join(k.digest()).join("meta.json");
    let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&meta).unwrap()).unwrap();
    v.as_object_mut().unwrap().remove("cell");
    std::fs::write(&meta, serde_json::to_vec(&v).unwrap()).unwrap();
}

/// An entry without its cell is recognised by its command line; when two
/// of the run's runners compile with the same one, it cannot be told
/// whose it was and stays.
#[test]
fn a_cellless_entry_under_a_shared_command_line_is_kept() {
    let t = TempDir::new("shared-cmd");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let twin = Runner {
        name: "cq".into(),
        ..copy_runner(true)
    };
    let a = named_case(&t.0, "a", "a bytes");
    let legacy = CellKey {
        version: "cp-0.8".into(),
        ..key_for(&a, &r, &t.0)
    };
    store_bytes(&cache, &t.0, "a × cp", &legacy, "l");
    drop_cell(&cache, &legacy);

    let both = [r.clone(), twin];
    let rec = prepare(&cache, std::slice::from_ref(&a), &both, &t.0, 1)
        .unwrap()
        .1;
    assert_eq!(rec.evicted_entries, 0);
    assert!(cache.dir().join(legacy.digest()).exists());

    let rec = prepare(&cache, std::slice::from_ref(&a), &[r], &t.0, 1)
        .unwrap()
        .1;
    assert_eq!(rec.evicted_entries, 1);
    assert!(!cache.dir().join(legacy.digest()).exists());
}

/// An entry whose metadata does not parse, or that has none, cannot be
/// looked up; eviction removes it and counts it.
#[test]
fn an_entry_without_readable_metadata_is_evicted() {
    let t = TempDir::new("bad-meta");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let a = named_case(&t.0, "a", "a bytes");
    let k = key_for(&a, &r, &t.0);
    store_bytes(&cache, &t.0, "a × cp", &k, "a bytes");
    let garbled = cache.dir().join("ab".repeat(32));
    std::fs::create_dir_all(&garbled).unwrap();
    std::fs::write(garbled.join("meta.json"), "{not json").unwrap();
    std::fs::write(garbled.join("artifact"), "x").unwrap();
    let bare = cache.dir().join("cd".repeat(32));
    std::fs::create_dir_all(&bare).unwrap();
    std::fs::write(bare.join("artifact"), "yy").unwrap();
    let bytes = dir_bytes(&garbled) + dir_bytes(&bare);

    let rec = prepare(&cache, std::slice::from_ref(&a), &[r], &t.0, 1)
        .unwrap()
        .1;
    assert_eq!(rec.evicted_entries, 2);
    assert_eq!(rec.evicted_bytes, bytes);
    assert!(!garbled.exists() && !bare.exists());
    assert!(cache.lookup(&k).is_some());
}

/// A rebuild that fails proves nothing about the entries: every entry of
/// that runner for the run's cells goes.
#[test]
fn a_failed_rebuild_clears_the_runner() {
    let t = TempDir::new("rebuild-fails");
    let cache = Cache::new(t.0.join("cache"));
    let r = Runner {
        compile: Some("/usr/bin/false {src} {out}".into()),
        ..copy_runner(true)
    };
    let cases = [
        named_case(&t.0, "a", "a bytes"),
        named_case(&t.0, "b", "b bytes"),
    ];
    for c in &cases {
        let cell = cell_name(&c.name, &r.name);
        store_bytes(&cache, &t.0, &cell, &key_for(c, &r, &t.0), "bytes");
    }
    let rec = prepare(&cache, &cases, std::slice::from_ref(&r), &t.0, 5)
        .unwrap()
        .1;
    match &rec.runners[0].check {
        Check::MismatchCleared {
            rebuilt, cleared, ..
        } => {
            assert_eq!(*rebuilt, None);
            assert_eq!(*cleared, 2);
        }
        other => panic!("{other:?}"),
    }
    for c in &cases {
        assert!(cache.lookup(&key_for(c, &r, &t.0)).is_none());
    }
}

/// A runner that fails its check loses the entries of the run's cells
/// only: those of its cells outside the run were not part of the check.
#[test]
fn a_stale_runner_keeps_its_entries_outside_the_run() {
    let t = TempDir::new("stale-outside");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let a = named_case(&t.0, "a", "a bytes");
    let z = named_case(&t.0, "z", "z bytes");
    store_bytes(&cache, &t.0, "a × cp", &key_for(&a, &r, &t.0), "older");
    store_bytes(&cache, &t.0, "z × cp", &key_for(&z, &r, &t.0), "older");

    let rec = prepare(
        &cache,
        std::slice::from_ref(&a),
        std::slice::from_ref(&r),
        &t.0,
        2,
    )
    .unwrap()
    .1;
    assert!(matches!(
        rec.runners[0].check,
        Check::MismatchCleared { cleared: 1, .. }
    ));
    assert!(cache.lookup(&key_for(&a, &r, &t.0)).is_none());
    assert!(cache.lookup(&key_for(&z, &r, &t.0)).is_some());
}

/// An entry whose file cannot be read fails the check like one whose
/// bytes changed.
#[test]
fn an_unreadable_entry_file_fails_the_check() {
    use std::os::unix::fs::PermissionsExt;
    let t = TempDir::new("unreadable");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let c = case_in(&t.0, "source bytes");
    let k = key_for(&c, &r, &t.0);
    store_bytes(&cache, &t.0, "k × cp", &k, "source bytes");
    let bin = cache.lookup(&k).unwrap().bin;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(std::fs::read(&bin).is_err(), "the test runs as a user");

    let rec = prepare(&cache, &[c], &[r], &t.0, 4).unwrap().1;
    assert_eq!(
        rec.runners[0].check,
        Check::MismatchCleared {
            cell: "k × cp".into(),
            cached: sha256_hex(b"source bytes"),
            on_disk: None,
            rebuilt: Some(sha256_hex(b"source bytes")),
            cleared: 1,
        }
    );
    assert!(cache.lookup(&k).is_none());
}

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
    cache.store(&k, &art, 12.5).unwrap();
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

#[test]
fn spot_check_keeps_a_matching_cache_and_empties_a_stale_one() {
    let t = TempDir::new("check");
    let cache = Cache::new(t.0.join("cache"));
    let r = copy_runner(true);
    let c = case_in(&t.0, "source bytes");
    let k = key_for(&c, &r, &t.0);
    let cases = [c];
    let runners = [r];

    let empty = spot_check(&cache, &cases, &runners, &t.0, 7).unwrap();
    assert_eq!(empty.check, Check::NoEntry);
    assert_eq!(empty.entries_found, 0);

    // an entry equal to what the compiler makes now
    let good = t.0.join("good");
    std::fs::write(&good, "source bytes").unwrap();
    cache.store(&k, &good, 3.0).unwrap();
    let rec = spot_check(&cache, &cases, &runners, &t.0, 7).unwrap();
    assert_eq!(rec.check, Check::Match);
    assert_eq!(rec.check_seed, 7);
    assert_eq!(rec.checked_cells, ["k × cp"]);
    assert!(cache.lookup(&k).is_some());

    // an entry the compiler no longer makes
    let stale = t.0.join("stale");
    std::fs::write(&stale, "older bytes").unwrap();
    cache.store(&k, &stale, 3.0).unwrap();
    let rec = spot_check(&cache, &cases, &runners, &t.0, 7).unwrap();
    assert_eq!(
        rec.check,
        Check::MismatchCleared {
            cell: "k × cp".into(),
            cached: sha256_hex(b"older bytes"),
            rebuilt: Some(sha256_hex(b"source bytes")),
        }
    );
    assert!(!cache.dir().exists());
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
    let art = t.0.join("art");
    std::fs::write(&art, build.to_string_lossy().as_bytes()).unwrap();
    cache.store(&k, &art, 1.0).unwrap();

    let rec = spot_check(&cache, &[c], &[r], &t.0, 3).unwrap();
    assert_eq!(rec.check, Check::Match);
    assert_eq!(
        std::fs::read_to_string(&build).unwrap(),
        build.to_string_lossy()
    );
}

/// Inputs outside the key (SDK, linker, toolchain revision) move one
/// toolchain at a time: a stale runner is caught whichever cell the seed
/// picks for the others, and its staleness empties every runner's entries.
#[test]
fn spot_check_checks_every_caching_runner() {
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
    let a = case_in(&t.0, "same bytes");
    let runners = [uncached, good, stale];
    for seed in 0..8 {
        let cache = Cache::new(t.0.join(format!("cache-{seed}")));
        let art = t.0.join("art");
        std::fs::write(&art, "same bytes").unwrap();
        cache
            .store(&key_for(&a, &runners[1], &t.0), &art, 1.0)
            .unwrap();
        let ok = spot_check(&cache, std::slice::from_ref(&a), &runners, &t.0, seed).unwrap();
        assert_eq!(ok.check, Check::Match);
        assert_eq!(ok.checked_cells, ["k × cp"]);

        std::fs::write(&art, "older bytes").unwrap();
        cache
            .store(&key_for(&a, &runners[2], &t.0), &art, 1.0)
            .unwrap();
        let rec = spot_check(&cache, std::slice::from_ref(&a), &runners, &t.0, seed).unwrap();
        assert_eq!(rec.entries_found, 2);
        assert_eq!(rec.checked_cells, ["k × cp", "k × cq"], "seed {seed}");
        assert_eq!(
            rec.check,
            Check::MismatchCleared {
                cell: "k × cq".into(),
                cached: sha256_hex(b"older bytes"),
                rebuilt: Some(sha256_hex(b"same bytes")),
            }
        );
        assert!(!cache.dir().exists());
    }
}

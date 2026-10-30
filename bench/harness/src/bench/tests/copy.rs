//! Putting an artifact at `{out}`: what fails a row, what rejects an
//! entry.

use super::*;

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

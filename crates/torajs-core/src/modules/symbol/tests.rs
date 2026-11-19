use super::*;
use std::path::Path;

fn key(identity: &str) -> ModuleKey {
    ModuleKey::of(identity)
}

#[test]
fn fixed_vectors() {
    let rows = [
        ("builtin:error", "76d2739757769147", "error"),
        ("builtin:internal/buffer", "b072a78c716a9f81", "buffer"),
        ("builtin:a/b", "6aab300ee3031c5a", "b"),
        ("builtin:a_b", "eac759677acd394e", "a_b"),
        ("./main.ts", "c27f06f4fc12880b", "main"),
        ("./lib/a.ts", "f7dd17e0979ce889", "a"),
        ("../shared/x.ts", "065180b048807b95", "x"),
        ("[stdin]", "a93690c2c8ea1c56", "_stdin_"),
        ("./lib/legacy.cjs#cjs", "ce3b8beb9f9696f0", "legacy"),
    ];
    for (identity, hex, stem) in rows {
        let k = key(identity);
        assert_eq!(k.hex(), hex, "{identity}");
        assert_eq!(k.stem, stem, "{identity}");
    }
    assert_eq!(
        key("builtin:error").member("init.TypeError"),
        "__tmr.error.76d2739757769147.init.TypeError"
    );
    assert_eq!(
        key("builtin:error").local("f"),
        "__tm.error.76d2739757769147.f"
    );
}

#[test]
fn file_identities() {
    let id = |m: &str, b: &str| file_identity(Path::new(m), Path::new(b)).unwrap();
    assert_eq!(id("/a/proj/main.ts", "/a/proj"), "./main.ts");
    assert_eq!(id("/a/proj/lib/a.ts", "/a/proj"), "./lib/a.ts");
    assert_eq!(id("/b/x/lib/a.ts", "/b/x"), "./lib/a.ts");
    assert_eq!(id("/a/shared/x.ts", "/a/proj"), "../shared/x.ts");
    assert_eq!(id("/a/proj/A.ts", "/a/proj"), "./A.ts");
}

#[cfg(unix)]
#[test]
fn file_identity_rejects_non_utf8() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let m = Path::new(OsStr::from_bytes(b"/a/proj/\xff.ts"));
    assert!(file_identity(m, Path::new("/a/proj")).is_err());
}

#[test]
fn stems() {
    assert_eq!(stem("./lib/.hidden"), "_hidden");
    assert_eq!(stem("./a.b.ts"), "a_b");
    assert_eq!(stem("./caf\u{e9}.ts"), "caf__");
    assert_eq!(stem("builtin:"), "_");
    assert_eq!(stem("builtin:Error"), "Error");
}

#[test]
fn local_and_member_round_trip() {
    let k = key("builtin:error");
    for x in ["f", "a.b", "x$$1", "__fncell_naked_x", "init"] {
        assert_eq!(k.local_of(&k.local(x)), Some(x));
        assert_eq!(k.member_of(&k.member(x)), Some(x));
    }
    assert_eq!(k.local_of(&k.member("init")), None);
    assert_eq!(k.member_of(&k.local("init")), None);
    assert_eq!(key("builtin:events").local_of(&k.local("f")), None);
    assert_eq!(k.local_of("__tm.error.76d2739757769147."), None);
    assert_eq!(k.local_of("__tm.error.76d2739757769148.f"), None);
}

#[test]
fn parse_splits_and_rejects() {
    let p = parse("__tmr.error.76d2739757769147.init.TypeError").unwrap();
    assert!(p.member);
    assert_eq!(
        (p.stem, p.hex, p.rest),
        ("error", "76d2739757769147", "init.TypeError")
    );
    let p = parse("__tm.a_b.eac759677acd394e.x$$1").unwrap();
    assert!(!p.member);
    assert_eq!(p.rest, "x$$1");
    for bad in [
        "main",
        "__tm.",
        "__tmx.a.b.c",
        "__tm.error.76d273975776914.f",
        "__tm.error.76D2739757769147.f",
        "__tm.error.76d2739757769147.",
        "__tm..76d2739757769147.f",
        "__tm.e-r.76d2739757769147.f",
    ] {
        assert_eq!(parse(bad), None, "{bad}");
    }
}

#[test]
fn builtin_names() {
    assert_eq!(
        builtin_identity("internal/buffer"),
        "builtin:internal/buffer"
    );
    assert_eq!(builtin_name("builtin:error"), Some("error"));
    assert_eq!(builtin_name("error"), None);
}

#[test]
fn keys_claim() {
    let mut keys = Keys::default();
    let a = keys.claim("./main.ts").unwrap();
    assert_eq!(keys.claim("./main.ts").unwrap(), a);
    for name in [
        "error",
        "events",
        "internal/buffer",
        "stream",
        "stream/promises",
        "http",
        "a/b",
        "a_b",
    ] {
        keys.claim(&builtin_identity(name)).unwrap();
    }
}

#[test]
fn keys_reject_a_shared_key() {
    let mut keys = Keys::default();
    keys.0.push((key("./a.ts"), "./other.ts".into()));
    let err = keys.claim("./a.ts").unwrap_err();
    assert!(
        err.contains("./other.ts") && err.contains("./a.ts"),
        "{err}"
    );
}

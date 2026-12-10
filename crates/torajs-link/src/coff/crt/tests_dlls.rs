//! The DLL table against the sources it is written from, read here by
//! a scanner of its own rather than `dlls.py`'s, and a link that meets
//! a name the table does not list.

use std::path::{Path, PathBuf};
use std::process::Command;

use torajs_pe::IMAGE_REL_AMD64_REL32;

use super::TEXT;
use super::dlls::{dll_of, rows};
use crate::coff::link::{PeLibs, PeLinkError, PeLinkInput, link_pe};
use crate::coff::write::object::{Object, Target};

#[test]
fn the_table_names_each_functions_dll() {
    assert_eq!(dll_of(b"NtWriteFile"), Some("ntdll.dll"));
    assert_eq!(dll_of(b"NtQueryVolumeInformationFile"), Some("ntdll.dll"));
    assert_eq!(dll_of(b"NtSetInformationFile"), Some("ntdll.dll"));
    assert_eq!(dll_of(b"WSAStartup"), Some("ws2_32.dll"));
    assert_eq!(dll_of(b"SystemFunction036"), Some("advapi32.dll"));
    assert_eq!(dll_of(b"ProcessPrng"), Some("bcryptprimitives.dll"));
    assert_eq!(dll_of(b"WriteFile"), Some("kernel32.dll"));
    // the runtime's own binding, not std's
    assert_eq!(dll_of(b"GlobalMemoryStatusEx"), Some("kernel32.dll"));
    // std's backtrace binds these
    assert_eq!(dll_of(b"RtlVirtualUnwind"), Some("kernel32.dll"));
    assert_eq!(dll_of(b"StackWalkEx"), Some("dbghelp.dll"));
    assert_eq!(dll_of(b"MessageBoxW"), None);
    assert_eq!(dll_of(b"RtlGenRandom"), None);
    let mut names: Vec<_> = rows().map(|r| r.1).collect();
    let n = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), n, "a name listed twice");
}

/// The quoted strings at the head of `s`, then the name after `fn`.
fn link_line(s: &str) -> Option<(Vec<&str>, &str)> {
    let mut rest = s.trim_start();
    let mut quoted = Vec::new();
    while let Some(r) = rest.strip_prefix('"') {
        let end = r.find('"')?;
        quoted.push(&r[..end]);
        rest = r[end + 1..].trim_start();
    }
    let name = rest.strip_prefix("fn")?.trim_start();
    let end = name.find(|c: char| !(c.is_alphanumeric() || c == '_'))?;
    Some((quoted, &name[..end]))
}

fn dll(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    if name.ends_with(".dll") {
        name
    } else {
        format!("{name}.dll")
    }
}

/// Every `(dll, name)` binding in `text`: `link!("dll" "abi" ["name"]
/// fn f`, and each `fn` of an `extern "system"` block whose attributes
/// name a library.
fn bindings(text: &str, out: &mut Vec<(String, String)>) {
    for (at, _) in text.match_indices("link!(") {
        if let Some((q, f)) = link_line(&text[at + 6..])
            && q.len() >= 2
        {
            out.push((dll(q[0]), q.get(2).copied().unwrap_or(f).to_string()));
        }
    }
    for (at, m) in text.match_indices("extern \"system\" {") {
        let head = &text[..at];
        let attrs = &head[head.rfind([';', '}']).map_or(0, |i| i + 1)..];
        let Some(lib) = attrs.rfind("link(name = \"").map(|i| &attrs[i + 13..]) else {
            continue;
        };
        let lib = dll(&lib[..lib.find('"').unwrap()]);
        let body = &text[at + m.len()..];
        // the block holds declarations only, so its first `}` ends it
        let body = &body[..body.find('}').unwrap()];
        for item in body.split(';') {
            let Some(i) = item.find("fn ") else { continue };
            let f = &item[i + 3..];
            let f = &f[..f.find('(').unwrap()];
            let name = match item.find("link_name = \"") {
                Some(k) => item[k + 13..].split('"').next().unwrap(),
                None => f.trim(),
            };
            out.push((lib.clone(), name.to_string()));
        }
    }
}

fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let p = e.unwrap().path();
        if p.is_dir() {
            walk(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            bindings(&std::fs::read_to_string(&p).unwrap(), out);
        }
    }
}

fn sysroot_library() -> PathBuf {
    let crate_dir = env!("CARGO_MANIFEST_DIR");
    let out = Command::new("rustc")
        .args(["--print", "sysroot"])
        .current_dir(crate_dir)
        .output()
        .unwrap();
    let root = String::from_utf8(out.stdout).unwrap();
    Path::new(root.trim()).join("lib/rustlib/src/rust/library")
}

#[test]
fn the_table_covers_std_and_the_runtime() {
    let mut found = Vec::new();
    let lib = sysroot_library();
    // std compiles backtrace/src in through a `#[path]` module
    for d in [
        "std/src",
        "backtrace/src",
        "core/src",
        "alloc/src",
        "panic_abort/src",
        "unwind/src",
    ] {
        walk(&lib.join(d), &mut found);
    }
    let from_std = found.len();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for e in std::fs::read_dir(&crates).unwrap() {
        let src = e.unwrap().path().join("src");
        if src.is_dir() {
            walk(&src, &mut found);
        }
    }
    // a scanner that finds nothing would pass anything
    assert!(from_std > 150, "{from_std} bindings in {}", lib.display());
    assert!(found.len() - from_std > 30, "the runtime's bindings");
    for (dll, name) in &found {
        assert_eq!(dll_of(name.as_bytes()), Some(dll.as_str()), "{name}");
    }
}

/// A one-function object whose `main` calls through `__imp_<f>`.
fn caller(f: &str) -> Vec<u8> {
    let mut o = Object::default();
    let s = o.section(".text", TEXT, 16, vec![0xff, 0x15, 0, 0, 0, 0, 0xc3]);
    o.define(
        crate::symbol::RowName::Ours(&crate::symbol::test_symbol("main")),
        s,
        0,
        true,
        true,
    );
    o.reloc(
        s,
        2,
        IMAGE_REL_AMD64_REL32,
        Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(
            &format!("__imp_{f}"),
        ))),
    );
    o.bytes()
}

fn link(obj: &[u8]) -> Result<crate::coff::link::PeLinked, PeLinkError> {
    link_pe(&PeLinkInput {
        objects: vec![("t.obj", obj)],
        libs: PeLibs::Archives(Vec::new()),
        entry: "main",
        crt_start: false,
    })
}

#[test]
fn a_name_outside_the_table_is_unresolved() {
    let Err(PeLinkError::Unresolved(names)) = link(&caller("MessageBoxW")) else {
        panic!("linked an import of no known DLL");
    };
    assert_eq!(names, ["__imp_MessageBoxW"]);
    let out = link(&caller("NtSetInformationFile")).unwrap();
    let imports = &out.layout.shape.imports;
    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].dll, "ntdll.dll");
    assert_eq!(imports[0].symbols, ["NtSetInformationFile"]);
}

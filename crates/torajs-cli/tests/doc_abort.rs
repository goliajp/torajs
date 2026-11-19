//! `tr doc` over files a desugar or the checker cannot take: the file
//! is still documented, without the types only the checker gives.

mod doc_support;

use doc_support::{project, tr_doc};

/// The text `tr doc` prints for `main` among `files`.
fn doc_of(tag: &str, files: &[(&str, &str)], main: &str) -> String {
    let dir = project(tag, files);
    let text = tr_doc(&dir, &[main]);
    std::fs::remove_dir_all(&dir).unwrap();
    text
}

/// A class extending an imported one, in a script and in a
/// declaration file: the import is not read for the check.
#[test]
fn a_class_extending_an_import_is_documented() {
    let text = doc_of(
        "abort-import",
        &[
            ("base.ts", "export class Base {\n  x = 1;\n}\n"),
            (
                "main.ts",
                "import { Base } from \"./base.ts\";\nexport class D extends Base {}\n\
                 export const k = 1;\nexport function f() {\n  return 1;\n}\n",
            ),
        ],
        "main.ts",
    );
    assert!(text.contains("\nclass D extends Base\n"), "{text}");
    assert!(text.contains("\nconst k: 1\n"), "{text}");
    let dts = doc_of(
        "abort-import-dts",
        &[(
            "main.d.ts",
            "export declare class D extends Base {}\nexport declare const k: number;\n",
        )],
        "main.d.ts",
    );
    assert_eq!(
        dts,
        "main.d.ts\n\ndeclare class D extends Base\n\nconst k: number\n"
    );
}

/// A field on a subclass of `Map`, and a class whose parent is
/// declared after it, which the class desugar does not take.
#[test]
fn a_class_the_desugar_refuses_is_documented() {
    let map = doc_of(
        "abort-map",
        &[(
            "main.ts",
            "export class Reg extends Map<string, number> {\n  count = 0;\n  \
             constructor(n: number) {\n    if (n) { super(); } else { super(); }\n  }\n}\n\
             export const k = 1;\nexport const a = [1, 2];\n",
        )],
        "main.ts",
    );
    assert_eq!(
        map,
        "main.ts\n\nclass Reg extends Map<string, number>\n  count\n  \
         constructor(n: number)\n\nconst k: 1\n\nconst a\n"
    );
    let later = doc_of(
        "abort-later",
        &[(
            "main.ts",
            "export class D extends B {}\nclass B {}\nexport const k = 1;\n",
        )],
        "main.ts",
    );
    assert_eq!(later, "main.ts\n\nclass D extends B\n\nconst k: 1\n");
}

/// A file whose check aborts is documented without the checker's
/// types, and `tr doc` itself ends cleanly.
#[test]
fn a_file_the_check_aborts_on_is_documented() {
    let mark = "abort-the-check-here";
    let dir = project(
        "abort-child",
        &[(
            "main.ts",
            format!("// {mark}\nexport const k = 1;\nexport const a = [1, 2];\n").as_str(),
        )],
    );
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_tr"))
        .args(["doc", "main.ts"])
        .env("TORAJS_CHECK_ABORT_ON", mark)
        .current_dir(&dir)
        .output()
        .unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert_eq!(text, "main.ts\n\nconst k: 1\n\nconst a\n");
}

/// A module `export *` reads is inferred on its own: one the desugar
/// refuses leaves the others their types.
#[test]
fn a_refused_module_behind_export_star_leaves_the_others_typed() {
    let text = doc_of(
        "abort-star",
        &[
            (
                "main.ts",
                "export * from \"./inner.ts\";\nexport const a = [1, 2];\n",
            ),
            (
                "inner.ts",
                "export class Reg extends Map<string, number> {\n  count = 0;\n  \
             constructor(n: number) {\n    if (n) { super(); } else { super(); }\n  }\n}\n\
                 export const j = [1];\n",
            ),
        ],
        "main.ts",
    );
    assert!(text.contains("\nconst a: number[]\n"), "{text}");
    assert!(text.contains("\nconst j  (from "), "{text}");
    assert!(
        text.contains("\nclass Reg extends Map<string, number>  (from "),
        "{text}"
    );
}

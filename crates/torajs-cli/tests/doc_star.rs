//! `tr doc` following `export * from` and `export * as ns from`: the
//! names passed on are the ones ECMA-262's GetExportedNames and
//! ResolveExport give (§16.2.1.6.2, §16.2.1.6.3), written out by hand.

mod doc_support;

use doc_support::{project, tr_doc};

const A: &str = r#"export * from "./b.ts";
export * from "./c.ts";
export * as ns from "./b.ts";
export const own: number = 0;
"#;

/// `export * from "./a.ts"` closes a cycle a -> b -> a.
const B: &str = r#"export * from "./a.ts";
/** From b. */
export function fromB(): void {}
export const clash: string = "b";
export const own: string = "b";
export { same } from "./d.ts";
export default 1;
"#;

const C: &str = r#"export const clash: number = 1;
export * from "./d.ts";
export type Only = { c: number };
"#;

const D: &str = r#"/** Same binding. */
export const same: boolean = true;
"#;

/// a's names: `ns` and `own` its own (b's `own` is hidden by it), then
/// from b `fromB`, `clash`, `same` (b's `default` is not passed on,
/// its `export *` of a gives nothing: a is already being read), from
/// c `Only`. `clash` is b's and c's, two bindings: ambiguous, so not
/// exported. `same` is b's and c's too, but both are d's binding: it
/// is exported, under the first `export *` that gives it.
///
/// b's names: its own, and through a `ns` (a's namespace of b) and
/// `Only` (c's); a's `own`, `clash` and `same` are b's own names.
/// The namespace `ns` lists every name of b: its own, `default`
/// included, then `ns` and `Only`.
const EXPECTED: &str = r#"a.ts

export * from "./b.ts"

function fromB(): void  (from "./b.ts")
  From b.

const same: boolean  (from "./b.ts")
  Same binding.

export * from "./c.ts"

type Only = { c: number }  (from "./c.ts")

export * as ns from "./b.ts"
  function fromB(): void
    From b.
  const clash: string
  const own: string
  const same: boolean
    Same binding.
  default 1
  export * as ns from "./b.ts"
  type Only = { c: number }

const own: number

b.ts

export * from "./a.ts"

export * as ns from "./b.ts"  (from "./a.ts")
  function fromB(): void
    From b.
  const clash: string
  const own: string
  const same: boolean
    Same binding.
  default 1
  export * as ns from "./b.ts"
  type Only = { c: number }

type Only = { c: number }  (from "./a.ts")

function fromB(): void
  From b.

const clash: string

const own: string

export { same } from "./d.ts"

default 1
"#;

#[test]
fn export_star_passes_on_names_as_ecma262_links_them() {
    let dir = project(
        "star",
        &[("a.ts", A), ("b.ts", B), ("c.ts", C), ("d.ts", D)],
    );
    let text = tr_doc(&dir, &["a.ts", "b.ts"]);
    let json = tr_doc(&dir, &["--json", "a.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(text, EXPECTED);
    // a node passed on keeps the `export *` it came through and names
    // the file it is declared in
    assert!(
        json.contains(
            "\"name\":\"same\",\"exportedAs\":[\"same\"],\"location\":{\"line\":2,\"col\":1}"
        ),
        "{json}"
    );
    assert!(
        json.contains("\"from\":\"./b.ts\",\"definedIn\":\"d.ts\""),
        "{json}"
    );
}

#[test]
fn export_star_of_a_missing_file_is_an_error() {
    let dir = project(
        "star-missing",
        &[("m.ts", "export * from \"./nope.ts\";\n")],
    );
    let (code, _, stderr) = doc_support::tr_doc_exit(&dir, &["m.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(code, Some(1));
    assert_eq!(stderr, "error: m.ts: `./nope.ts`: no such module\n");
}

#[test]
fn a_named_reexport_of_a_missing_file_is_an_error() {
    let dir = project(
        "named-missing",
        &[(
            "m.ts",
            "export { x } from \"./missing\";\nexport const k = 1;\n",
        )],
    );
    let (code, _, stderr) = doc_support::tr_doc_exit(&dir, &["m.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(code, Some(1));
    assert_eq!(stderr, "error: m.ts: `./missing`: no such module\n");
}

/// A name re-exported from a module that does not export it is a
/// SyntaxError when the module is linked (ECMA-262 §16.2.1.6.4), which
/// `tr build` reports too; so is a name two `export *` give
/// ambiguously.
#[test]
fn a_reexported_name_that_does_not_resolve_is_an_error() {
    let dir = project(
        "named-unresolved",
        &[
            ("m.ts", "export { zz } from \"./have.ts\";\n"),
            ("n.ts", "export { clash } from \"./c.ts\";\n"),
            ("have.ts", "export const a = 1;\n"),
            (
                "c.ts",
                "export * from \"./d1.ts\";\nexport * from \"./d2.ts\";\n",
            ),
            ("d1.ts", "export const clash = 1;\n"),
            ("d2.ts", "export const clash = 2;\n"),
        ],
    );
    let (code, _, stderr) = doc_support::tr_doc_exit(&dir, &["m.ts"]);
    let (code_n, _, stderr_n) = doc_support::tr_doc_exit(&dir, &["n.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(code, Some(1));
    assert_eq!(
        stderr,
        "error: m.ts: `./have.ts`: requested binding 'zz' does not resolve \
         (missing, ambiguous or circular export)\n"
    );
    assert_eq!(code_n, Some(1));
    assert_eq!(
        stderr_n,
        "error: n.ts: `./c.ts`: requested binding 'clash' does not resolve \
         (missing, ambiguous or circular export)\n"
    );
}

/// A name re-exported from a module whose `export *` reads a module
/// `tr doc` does not (a package it cannot find) may come from there:
/// not an error, also two stars down. A name missing where no such star
/// is on the way stays one.
#[test]
fn a_name_an_unread_star_may_give_is_not_an_error() {
    let dir = project(
        "named-opaque-star",
        &[
            ("a.ts", "export { x } from \"./b.ts\";\n"),
            ("b.ts", "export * from \"some-pkg\";\n"),
            ("c.ts", "export { y } from \"./d.ts\";\n"),
            ("d.ts", "export * from \"./b.ts\";\nexport const k = 1;\n"),
            ("e.ts", "export { zz } from \"./f.ts\";\n"),
            ("f.ts", "export * from \"./g.ts\";\n"),
            ("g.ts", "export const k = 1;\n"),
        ],
    );
    let a = tr_doc(&dir, &["a.ts"]);
    let c = tr_doc(&dir, &["c.ts"]);
    let (code_e, _, stderr_e) = doc_support::tr_doc_exit(&dir, &["e.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(a, "a.ts\n\nexport { x } from \"./b.ts\"\n");
    assert_eq!(c, "c.ts\n\nexport { y } from \"./d.ts\"\n");
    assert_eq!(code_e, Some(1));
    assert_eq!(
        stderr_e,
        "error: e.ts: `./f.ts`: requested binding 'zz' does not resolve \
         (missing, ambiguous or circular export)\n"
    );
}

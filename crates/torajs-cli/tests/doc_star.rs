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

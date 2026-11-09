//! `tr doc --lint`: one case per rule of `deno doc --lint`, each
//! expected diagnostic written out by hand against the source lines.

mod doc_support;

use doc_support::{project, tr_doc, tr_doc_exit};

const LINT: &str = r#"import { Pub, Priv } from "./types.ts";
export type { Pub } from "./types.ts";

/** Documented. */
export function good(): number {
  return 1;
}

export function noDoc(): void {}

/** Returns a value without saying what. */
export function noReturn() {
  return 1;
}

/** Returns nothing, so returns void. */
export function quiet() {
  if (Math.random() > 2) {
    return;
  }
  const f = () => {
    return 2;
  };
  f();
}

/** Typed by its form. */
export const lit = 1;

/** An operator applied to a literal. */
export const neg = -1;

/** A call. */
export const called = good();

/** Typed by the form of the variable it reads. */
export const alias = lit;

interface Hidden {
  x: number;
}

/** Names a type that is not exported. */
export function leak(h: Hidden): number {
  return h.x;
}

/** Names an exported type, and one only imported. */
export function both(p: Pub, q: Priv): void {}

/** A class. */
export class Box {
  /** Has a type. */
  size: number = 0;
  count = 0;
  label;
  private secret = Math.random();
  /** Builds one. */
  constructor(size: number) {
    this.size = size;
  }
  /** Gets it. */
  get(): number {
    return this.size;
  }
  put(v: number) {
    this.size = v;
  }
}

/** Shape. */
export interface Shape {
  /** Area. */
  area(): number;
  name: string;
}

/**
 * @ignore
 */
export function skipped() {
  return 1;
}

/** @deprecated use good */
export function old(): number {
  return 0;
}
"#;

const TYPES: &str = r#"export interface Pub {
  a: number;
}

/** Not exported by lint.ts. */
export interface Priv {
  /** B. */
  b: number;
}
"#;

/// Line 9 `noDoc` has no JSDoc; 12 `noReturn` returns 1 unannotated
/// (17 `quiet` returns nothing, its arrow's `return 2` is the arrow's);
/// 31 `-1` and 34 a call give no type by their form (28 `1` and 37
/// `lit`, a variable typed by its form, do); 44 and 49 name `Hidden`,
/// declared here unexported, and `Priv`, imported but not exported;
/// in `Box` 55 `count` lacks a JSDoc, 56 `label` a JSDoc and a type,
/// 66 `put` a JSDoc (it returns nothing); `secret` is private; in
/// `Shape` 75 `name` lacks a JSDoc;
/// `skipped` is `@ignore`d and `old` documented by `@deprecated`.
/// `Pub`, exported through `export type { Pub } from`, is linted where
/// it is declared: it and its member `a` lack a JSDoc.
const EXPECTED: &str = "\
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> lint.ts:9:17
error[missing-return-type]: exported function is missing an explicit return type annotation
  --> lint.ts:12:17
error[missing-explicit-type]: exported symbol is missing an explicit type annotation
  --> lint.ts:31:14
error[missing-explicit-type]: exported symbol is missing an explicit type annotation
  --> lint.ts:34:14
error[private-type-ref]: public type 'leak' references private type 'Hidden'
  --> lint.ts:44:1
  hint: make the referenced type public or remove the reference
error[private-type-ref]: public type 'both' references private type 'Priv'
  --> lint.ts:49:1
  hint: make the referenced type public or remove the reference
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> lint.ts:55:3
error[missing-explicit-type]: exported symbol is missing an explicit type annotation
  --> lint.ts:56:3
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> lint.ts:56:3
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> lint.ts:66:3
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> lint.ts:75:3
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> types.ts:1:18
error[missing-jsdoc]: exported symbol is missing JSDoc documentation
  --> types.ts:2:3
";

#[test]
fn lint_reports_each_rule_where_the_declaration_is() {
    let dir = project("lint", &[("lint.ts", LINT), ("types.ts", TYPES)]);
    let (code, stdout, stderr) = tr_doc_exit(&dir, &["--lint", "lint.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(stderr, EXPECTED);
    assert_eq!(stdout, "");
    assert_eq!(code, Some(1));
}

/// Everything documented and typed: no diagnostic, exit 0.
const CLEAN: &str = r#"/** A count. */
export const n: number = 1;

/** Doubles. */
export function twice(x: number): number {
  return x * 2;
}

/** A pair. */
export type Pair = [number, number];
"#;

#[test]
fn lint_passes_a_documented_module_and_refuses_json() {
    let dir = project("lint-clean", &[("clean.ts", CLEAN)]);
    let out = tr_doc(&dir, &["--lint", "clean.ts"]);
    let (code, _, stderr) = tr_doc_exit(&dir, &["--lint", "--json", "clean.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(out, "");
    assert_eq!(code, Some(2), "{stderr}");
}

/// A class exported only as `export default Foo;` is public: a
/// function returning it references no private type, while one taking
/// the unexported `Bar` does.
const DEFAULT: &str = r#"/** A class. */
class Foo {}

/** A shape. */
interface Bar {
  /** A. */
  a: number;
}

/** The default. */
export default Foo;

/** Makes one. */
export function make(): Foo {
  return new Foo();
}

/** Reads one. */
export function read(b: Bar): number {
  return b.a;
}
"#;

#[test]
fn lint_counts_a_default_exported_class_as_public() {
    let dir = project("lint-default", &[("def.ts", DEFAULT)]);
    let (code, stdout, stderr) = tr_doc_exit(&dir, &["--lint", "def.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        stderr,
        "error[private-type-ref]: public type 'read' references private type 'Bar'\n  \
         --> def.ts:19:1\n  hint: make the referenced type public or remove the reference\n"
    );
    assert_eq!(stdout, "");
    assert_eq!(code, Some(1));
}

/// `export default Bar;` of an interface makes it public too.
#[test]
fn lint_counts_a_default_exported_interface_as_public() {
    let src = "/** A shape. */\ninterface Bar {\n  /** A. */\n  a: number;\n}\n\n\
               /** The default. */\nexport default Bar;\n\n/** Reads one. */\n\
               export function read(b: Bar): number {\n  return b.a;\n}\n";
    let dir = project("lint-default-iface", &[("def.ts", src)]);
    let (code, stdout, stderr) = tr_doc_exit(&dir, &["--lint", "def.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(stderr, "");
    assert_eq!(stdout, "");
    assert_eq!(code, Some(0));
}

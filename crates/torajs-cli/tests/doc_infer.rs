//! `tr doc` printing the types declarations leave out. Each expected
//! type is what tsc's declaration emit (`--strict`) writes for the same
//! source, or no type where a single-file check cannot know it.

mod doc_support;

use doc_support::{project, tr_doc};

/// The text `tr doc` prints for the one file `src`, beside an
/// `other.ts` exporting `ext`.
fn doc_of(tag: &str, src: &str) -> String {
    let dir = project(
        tag,
        &[("main.ts", src), ("other.ts", "export const ext = 1;\n")],
    );
    let text = tr_doc(&dir, &["main.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    text
}

/// Declarations written without a type, which print the checker's.
/// A `const` initialized by a literal has the literal's type and any
/// other binding the widened one, as tsc's declaration emit writes
/// them; what reads an import, or what the checker does not type,
/// prints no type.
const INFERRED: &str = r#"import { ext } from "./other.ts";
export const x = 1;
export let y = 1;
export const s = "a";
export let s2 = 'b';
export const neg = -2.5;
export function mk(): Map<string, number> {
  return new Map<string, number>();
}
export const m = mk();
export function maybe(): string | null {
  return null;
}
export const n = maybe();
export function either(c: boolean): number | string {
  return c ? 1 : "a";
}
export const u = either(true);
export function wrap<T>(v: T): T[] {
  return [v];
}
export const w = wrap;
export const o = { wrap };
export function g() {
  return "a";
}
export function g2(c: boolean) {
  if (c) {
    return 1;
  } else {
    return "x";
  }
}
export function g3(c: boolean) {
  if (c) {
    return 1;
  }
}
export function g4() {
  console.log(1);
}
export function id<T>(v: T) {
  return v;
}
export const f = (a: number): string => "v" + a;
export const f3 = function (a: string) {
  return a.length;
};
export const f4 = async (a: number) => a;
export const e1 = ext;
export const e2 = ext + 1;
export function useExt() {
  return ext;
}
export const j = JSON.parse("1");
export const obj = { a: 1, "b-c": "x" };
export const arr = [1, 2];
export const st = new Set<number>();
export async function af() {
  return 1;
}
"#;

const INFERRED_TEXT: &str = r#"inferred.ts

const x: 1

let y: number

const s: "a"

let s2: string

const neg: -2.5

function mk(): Map<string, number>

const m: Map<string, number>

function maybe(): string | null

const n: string | null

function either(c: boolean): number | string

const u: string | number

function wrap<T>(v: T): T[]

const w: typeof wrap

const o: { wrap: typeof wrap }

function g(): string

function g2(c: boolean)

function g3(c: boolean)

function g4(): void

function id<T>(v: T)

const f: (a: number) => string

const f3: (a: string) => number

const f4: (a: number) => Promise<number>

const e1

const e2

function useExt()

const j: any

const obj: { a: number; "b-c": string }

const arr: number[]

const st

async function af(): Promise<number>
"#;

#[test]
fn doc_prints_inferred_types() {
    let dir = project(
        "inferred",
        &[
            ("inferred.ts", INFERRED),
            ("other.ts", "export const ext = 1;\n"),
        ],
    );
    let text = tr_doc(&dir, &["inferred.ts"]);
    let json = tr_doc(&dir, &["--json", "inferred.ts"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(text, INFERRED_TEXT);
    // an arrow's signature fills the node's parameters and return
    assert!(json.contains(
        "\"signature\":\"const f: (a: number) => string\",\"typeParams\":[],\"params\":\
         [{\"name\":\"a\",\"type\":\"number\",\"optional\":false,\"rest\":false,\
         \"hasDefault\":false}],\"returnType\":\"string\",\"type\":\"(a: number) => string\""
    ));
    // what is not known is null, not a guess
    assert!(json.contains(
        "\"signature\":\"const e1\",\"typeParams\":[],\"params\":[],\
         \"returnType\":null,\"type\":null"
    ));
}

/// What the checker reads only once the desugars have run: a class
/// instance, a derived constructor's `super(...)`, a built-in class, a
/// generic function as a value. A `this` no class declares is not
/// known.
#[test]
fn doc_types_what_the_desugars_rewrite() {
    let src = r#"export class C {}
export const c = new C();
export const o = { n: 1, get() { return this.n; } };
export class B { x = 1 }
export class D extends B { constructor() { super(); } }
export const e = new Error("x");
export function wrap<T>(v: T): T[] { return [v]; }
export const fs = [wrap];
"#;
    let want = "main.ts\n\nclass C\n\nconst c: C\n\nconst o\n\nclass B\n  x\n\n\
                class D extends B\n  constructor()\n\nconst e: Error\n\n\
                function wrap<T>(v: T): T[]\n\nconst fs: (typeof wrap)[]\n";
    assert_eq!(doc_of("desugared", src), want);
}

/// A value made from an import through other bindings, functions and
/// classes is not known either; a parameter of the import's name
/// shadows it.
#[test]
fn doc_leaves_out_what_an_import_reaches() {
    let src = r#"import { ext } from "./other.ts";
const a = ext;
export const b = a;
function h() { return ext; }
export const v = h();
function h2() { const t = ext; return t; }
export const v2 = h2();
const g = () => ext;
export const v3 = g();
class K { m() { return ext; } }
export const k = new K();
export const km = new K().m();
export function sh(ext: number) { return ext; }
export function fa(a: number) { return a; }
"#;
    let want = "main.ts\n\nconst b\n\nconst v\n\nconst v2\n\nconst v3\n\nconst k\n\nconst km\n\n\
                function sh(ext: number): number\n\nfunction fa(a: number): number\n";
    assert_eq!(doc_of("unseen", src), want);
}

/// A `return;` beside returns of a value adds `undefined`.
#[test]
fn doc_adds_undefined_for_a_bare_return() {
    let src = r#"export function r(c: boolean) { if (c) return 1; return; }
export function r2(c: boolean) { if (c) { return "a"; } return; }
export function r3() { return; }
"#;
    let want = "main.ts\n\nfunction r(c: boolean): 1 | undefined\n\n\
                function r2(c: boolean): \"a\" | undefined\n\nfunction r3(): void\n";
    assert_eq!(doc_of("bare-return", src), want);
}

/// An async function returning a promise returns the promise of what
/// it settles to.
#[test]
fn doc_awaits_a_returned_promise() {
    let src = r#"export async function ap() { return Promise.resolve(1); }
export const ap2 = async () => Promise.resolve("s");
"#;
    let want = "main.ts\n\nasync function ap(): Promise<number>\n\n\
                const ap2: () => Promise<string>\n";
    assert_eq!(doc_of("awaited", src), want);
}

/// A nullable promise settles with its inner value or the nullish one,
/// in one flat union.
#[test]
fn doc_flattens_a_returned_nullable_promise() {
    let src = r#"function mk(c: boolean): Promise<number> | undefined { return c ? Promise.resolve(7) : undefined; }
function mk2(c: boolean): Promise<string | undefined> | undefined { return c ? Promise.resolve("s") : undefined; }
export async function an(c: boolean) { return mk(c); }
export async function an2(c: boolean) { return mk2(c); }
"#;
    let want = "main.ts\n\nasync function an(c: boolean): Promise<number | undefined>\n\n\
                async function an2(c: boolean): Promise<string | undefined>\n";
    assert_eq!(doc_of("nullable-promise", src), want);
}

/// A binding declared without an initializer is `any`.
#[test]
fn doc_types_an_uninitialized_binding_any() {
    let src = "export let x;\nexport var x2;\n";
    assert_eq!(
        doc_of("uninit", src),
        "main.ts\n\nlet x: any\n\nvar x2: any\n"
    );
}

/// tsc's spellings: a conditional of literals widens, `true | false`
/// is `boolean`, a template without substitutions is a literal, a
/// function's name in an object or an array is `typeof` it, and a
/// function expression's parameters keep their names.
#[test]
fn doc_spells_types_as_tsc_does() {
    let src = r#"let cc = Math.random() > 0.5;
export const z = cc ? 1 : 2;
export const tf = (q: boolean) => q ? true : false;
export function bb(q: boolean) { if (q) return true; return false; }
export function tn(q: boolean) { if (q) return true; return 1; }
export const tl = `abc`;
export function fp(a: number, b: string) { return a; }
export const fpv = [fp];
export const fo = { fp, f: (a: number, b: string) => b };
"#;
    let want = "main.ts\n\nconst z: number\n\nconst tf: (q: boolean) => boolean\n\n\
                function bb(q: boolean): boolean\n\nfunction tn(q: boolean): true | 1\n\n\
                const tl: \"abc\"\n\nfunction fp(a: number, b: string): number\n\n\
                const fpv: (typeof fp)[]\n\n\
                const fo: { fp: typeof fp; f: (a: number, b: string) => string }\n";
    assert_eq!(doc_of("spelled", src), want);
}

/// A `const` keeps its initializer's type when that is one literal: a
/// literal, in parentheses or behind `+` / `-`, another such `const`, a
/// template of string and number literals, a `||` / `&&` / `??` or a
/// conditional that gives one; a union of literals widens, `typeof`
/// and what an import gives print no type, and a union whose literal
/// members tsc orders by when it made them prints none either. Each
/// type is what tsc 6.0.3 writes for the same file.
const LITERALS: &str = r#"import { ext } from "./other.ts";
let cc = Math.random() > 0.5;
export const z1 = cc ? 1 : 2;
export const z2 = Math.random() > 0.5 ? 1 : 2;
const k = true;
export const z3 = k ? 1 : 2;
export function zf(b: boolean) { const z = b ? 1 : 2; return z; }
export const c5 = cc ? 1 : "abc";
const c1 = 1;
export const c2 = c1;
export const c3 = c2;
let lv = 1;
export const a = lv || 2;
export const b = (1);
export const t = cc ? "a" : "b";
export const tp = `a${c1}b${"x"}`;
export const tq = `a${lv}`;
export const tb = `a${true}`;
export const l1 = 1 || 2;
export const l2 = 0 || 2;
export const l3 = 1 && "a";
export const l4 = null ?? 2;
export const nz = -0;
export const p1 = +1;
export const p3 = -c1;
export const n1 = !0;
export const q1 = cc ? c1 : 1;
export let lt = c1;
export const ty = typeof lv;
export const e3 = ext || 1;
"#;

const LITERALS_TEXT: &str = "main.ts

const z1: number

const z2: number

const z3: number

function zf(b: boolean)

const c5: string | number

const c2: 1

const c3: 1

const a: number

const b: 1

const t: string

const tp: \"a1bx\"

const tq: string

const tb: string

const l1: 1

const l2: 2

const l3: \"a\"

const l4: 2

const nz: 0

const p1: 1

const p3: number

const n1: true

const q1: 1

let lt: number

const ty

const e3
";

#[test]
fn doc_keeps_a_const_of_one_literal_type() {
    assert_eq!(doc_of("literals", LITERALS), LITERALS_TEXT);
}

/// A class nested in a function, reading its locals, that the class
/// desugar declines (here for its type parameter) stops the checker,
/// which panics on it: nothing in the file gets the checker's types,
/// and `tr doc` still prints the file. What a literal gives needs no
/// checker.
#[test]
fn doc_skips_the_checker_on_what_it_panics_on() {
    let src = r#"export function outer() {
  const x = 1;
  class C<T> { m(): number { return x; } }
  return 0;
}
export const k = 1;
export let y = 2;
export function twice(a: number) { return a * 2; }
"#;
    let want = "main.ts\n\nfunction outer(): number\n\nconst k: 1\n\nlet y\n\n\
                function twice(a: number)\n";
    assert_eq!(doc_of("declined-class", src), want);
}

/// An instance of a class no declaration file can name (a class
/// expression's, or a class declared in a function) is spelled by its
/// shape in tsc 6.0.3's output, which the checker does not keep: it
/// prints no type, and never the name a desugar gave the class. A
/// top-level class's instance is the class's name.
#[test]
fn doc_leaves_out_an_instance_of_a_class_without_a_name() {
    let src = r#"export class Foo { x = 1; }
export function mk() { return new Foo(); }
const Bar = class { y = 2; };
export function mk2() { return new Bar(); }
export const inst2 = new Bar();
export const K = class Named { z = 1; };
export function mk3() { return new K(); }
export function local() { class L { v = 1; } return new L(); }
export const inst = new Foo();
"#;
    let want = "main.ts\n\nclass Foo\n  x\n\nfunction mk(): Foo\n\nfunction mk2()\n\n\
                const inst2\n\nconst K\n\nfunction mk3()\n\nfunction local()\n\n\
                const inst: Foo\n";
    assert_eq!(doc_of("class-expr", src), want);
}

/// An arrow or function expression that returns nothing and throws on
/// every path returns `never` (`Promise<never>` when async), as tsc
/// 6.0.3 infers it; a function declaration of the same body `void`,
/// and so does an expression that may run off its end.
#[test]
fn doc_gives_never_to_an_expression_that_only_throws() {
    let src = r#"export const f = () => { throw new Error("x"); };
export const g = function () { throw new Error("x"); };
export function h() { throw new Error("x"); }
export const i = (a: number) => { if (a) { throw 1; } else { throw 2; } };
export const j = () => { console.log(1); };
export const k = async () => { throw 1; };
export const l = () => { { throw 1; } };
export const m = (a: number) => { if (a) { throw 1; } };
export const o = (a: number) => { console.log(a); throw 1; };
export const p = () => { try { throw 1; } finally { console.log(1); } };
export const q = () => { try { throw 1; } catch { console.log(2); } };
"#;
    let want = "main.ts\n\nconst f: () => never\n\nconst g: () => never\n\n\
                function h(): void\n\nconst i: (a: number) => never\n\n\
                const j: () => void\n\nconst k: () => Promise<never>\n\n\
                const l: () => never\n\nconst m: (a: number) => void\n\n\
                const o: (a: number) => never\n\nconst p: () => never\n\n\
                const q: () => void\n";
    assert_eq!(doc_of("never", src), want);
}

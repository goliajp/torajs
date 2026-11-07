//! `tr doc` over a three-file package: the text and the JSON it prints
//! for the package's `exports` entries, written out by hand.

use std::path::PathBuf;
use std::process::Command;

const PACKAGE: &str = "{\n  \"name\": \"demo\",\n  \"exports\": {\n    \".\": \"./index.ts\",\n    \
                       \"./shapes\": { \"types\": \"./shapes.d.ts\", \"import\": \"./shapes.ts\" },\n    \
                       \"./util\": \"./util.ts\"\n  }\n}\n";

const INDEX: &str = r#"/**
 * Adds two numbers.
 *
 * @param a the first
 */
export function add(a: number, b: number = 1): number {
  return a + b;
}

/** The answer. */
export const answer = 42;

export let label: string = "x";

// not a doc comment
function scale(x: number, ...rest: Array<number>): number {
  return x * rest.length;
}

export { scale as times };
export * as util from "./util.ts";
export * from "./util.ts";

/** Greets. */
export default function greet(name?: string): string {
  return "hi " + name;
}
"#;

const SHAPES: &str = r#"/** Anything with an area. */
export interface Shape {
  /** The area. */
  area(): number;
  readonly name: string;
  tag?: string;
}

export type Pair<A, B = A> = { fst: A; snd: B };

/** Colors. */
export enum Color {
  Red,
  Green = 2,
}

/** A base shape. */
export abstract class Base implements Shape {
  readonly name: string;
  protected sides: number = 0;
  constructor(name: string) {
    this.name = name;
  }
  /** Computes the area. */
  abstract area(): number;
  static unit(): number {
    return 1;
  }
  private secret(): void {}
  get label(): string {
    return this.name;
  }
}
"#;

const UTIL: &str = r#"export const PI: number = 3.14;

/** Two of it. */
export function twice<T>(x: T, pair: Map<string, T>): T[] {
  return [x, x];
}
"#;

const TEXT: &str = include_str!("doc_command.txt");
const JSON: &str = include_str!("doc_command.json");

fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tr-doc-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, src) in files {
        std::fs::write(dir.join(name), src).unwrap();
    }
    dir
}

fn tr_doc(dir: &PathBuf, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("doc")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "tr doc failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn doc_prints_the_package_exports() {
    let dir = project(
        "package",
        &[
            ("package.json", PACKAGE),
            ("index.ts", INDEX),
            ("shapes.ts", SHAPES),
            ("util.ts", UTIL),
        ],
    );
    let text = tr_doc(&dir, &[]);
    let json = tr_doc(&dir, &["--json"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(text, TEXT);
    assert_eq!(json.trim_end(), JSON.trim_end());
    // one node per export the sources write: each export statement
    // here exports exactly one name
    let exports: usize = [INDEX, SHAPES, UTIL]
        .iter()
        .map(|s| s.lines().filter(|l| l.starts_with("export ")).count())
        .sum();
    assert_eq!(json.matches("\"exportedAs\":").count(), exports);
}

/// `./package.json` and a `*` pattern sit beside the one script entry.
const OVER_PACKAGE: &str = "{\"exports\": {\".\": \"./over.ts\", \"./package.json\": \"./package.json\", \
                            \"./data/*\": \"./data/*.json\"}}\n";

const OVER: &str = r#"/** Parses a number. */
export function parse(s: string): number;
/** Parses a list. */
export function parse(s: string[]): number[];
export function parse(s: any): any {
  return s;
}

function pick(a: number): number;
function pick(a: any): any {
  return a;
}
export { pick as choose };

/** Plain. */
/**/
export function plain(
  a: number,
  b: string,
): void {}

// see /** not a doc */
export const k: number = 1;

/** Holds a value. */
export class Box {
  /** By name. */
  get(name: string): string;
  get(index: number): string;
  get(key: any): string {
    return "";
  }
  static of(): Box {
    return new Box();
  }
}
"#;

const OVER_TEXT: &str = r#"over.ts (.)

function parse(s: string): number
  Parses a number.

function parse(s: string[]): number[]
  Parses a list.

function pick(a: number): number  (exported as choose)

function plain(a: number, b: string): void
  Plain.

const k: number

class Box
  Holds a value.
  get(name: string): string
    By name.
  get(index: number): string
  static of(): Box
"#;

#[test]
fn doc_prints_overload_signatures_and_skips_non_script_entries() {
    let dir = project(
        "overloads",
        &[("package.json", OVER_PACKAGE), ("over.ts", OVER)],
    );
    let text = tr_doc(&dir, &[]);
    let json = tr_doc(&dir, &["--json"]);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(text, OVER_TEXT);
    // one entry: package.json is data and `./data/*` a pattern
    assert_eq!(json.matches("\"path\":").count(), 1);
}

#[test]
fn usage_descriptions_share_one_column() {
    let out = Command::new(env!("CARGO_BIN_EXE_tr"))
        .arg("--help")
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let mut checked = 0;
    for line in text.lines() {
        let Some(spec) = line.strip_prefix("    ").filter(|s| !s.starts_with(' ')) else {
            continue;
        };
        // a spec too long for the column runs past it
        if let Some(gap) = spec.find("  ").filter(|&g| 4 + g + 2 <= 25) {
            let col = 4 + gap + spec[gap..].len() - spec[gap..].trim_start().len();
            assert_eq!(col, 25, "misaligned: {line:?}");
            checked += 1;
        }
    }
    assert!(checked >= 10, "only {checked} usage lines checked");
}

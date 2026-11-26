//! The TypeScript the program gets for `Headers` ([`super::headers`]
//! decides when): the class, the name and value checks its operations
//! share, and the helper that converts a constructor `init`. `$HDR` is
//! the name the class is declared as.

use super::fetch_demand::Lean;

mod init;
mod lean;

pub(super) use init::INIT_FN_SRC;

/// The checks, the class's opening and its fields.
const HEAD: &str = r#"
// a tchar (RFC 9110 §5.6.2): ALPHA, DIGIT or one of !#$%&'*+-.^_`|~
function __Headers_tchar(c: number): boolean {
  if ((c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57)) {
    return true;
  }
  switch (c) {
    case 33:
    case 35:
    case 36:
    case 37:
    case 38:
    case 39:
    case 42:
    case 43:
    case 45:
    case 46:
    case 94:
    case 95:
    case 96:
    case 124:
    case 126:
      return true;
  }
  return false;
}
function __Headers_name(name: string): string {
  let ok = name.length > 0;
  for (let i = 0; ok && i < name.length; i++) {
    ok = __Headers_tchar(name.charCodeAt(i));
  }
  if (!ok) {
    throw new TypeError("Invalid header name: \"" + name + "\"");
  }
  return name.toLowerCase();
}
function __Headers_ws(c: number): boolean {
  return c === 32 || c === 9 || c === 10 || c === 13;
}
function __Headers_value(value: string): string {
  let lo = 0;
  let hi = value.length;
  while (lo < hi && __Headers_ws(value.charCodeAt(lo))) {
    lo++;
  }
  while (hi > lo && __Headers_ws(value.charCodeAt(hi - 1))) {
    hi--;
  }
  for (let i = 0; i < value.length; i++) {
    const c = value.charCodeAt(i);
    if (c > 255 || (i >= lo && i < hi && (c === 0 || c === 10 || c === 13))) {
      throw new TypeError("Invalid header value: \"" + value + "\"");
    }
  }
  return lo === 0 && hi === value.length ? value : value.slice(lo, hi);
}
class $HDR {
  #names: string[] = [];
  #values: string[] = [];
  #combined: string[] | undefined = undefined;
"#;

/// The constructor of the class whose `init` the helper converts.
const CTOR_INIT: &str = r#"  constructor(init?: any) {
    if (init !== undefined) {
      const list: string[][] = __Headers_init(init);
      for (let i = 0; i < list.length; i++) {
        const pair = list[i];
        if (pair.length !== 2) {
          throw new TypeError("Each header pair must be a [name, value] tuple, found length " + pair.length);
        }
        this.#append(pair[0], pair[1]);
      }
    }
  }
"#;

/// The constructor of the class no `init` reaches.
const CTOR_NONE: &str = "  constructor() {}\n";

/// The append steps the constructor's fill shares with `append`.
const PRIV_APPEND: &str = r#"  #append(name: string, value: string): void {
    const v = __Headers_value(value);
    this.#names.push(__Headers_name(name));
    this.#values.push(v);
    this.#combined = undefined;
  }
"#;

/// The operations of the full class.
const OPS_FULL: &str = r#"  // each operation converts its arguments, in order, to strings and
  // runs its steps on those: a call through an any receiver may hand
  // it other values, and a template literal is ToString (a symbol
  // throws) that a typed string argument passes through unchanged
  append(name: string, value: string): void {
    this.#append(`${name}`, `${value}`);
  }
  delete(name: string): void {
    this.#replace(__Headers_name(`${name}`), "", false);
  }
  get(name: string): string | null {
    return this.#get(__Headers_name(`${name}`));
  }
  #get(n: string): string | null {
    let out: string | null = null;
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        out = out === null ? this.#values[i] : out + ", " + this.#values[i];
      }
    }
    return out;
  }
  getSetCookie(): string[] {
    const out: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === "set-cookie") {
        out.push(this.#values[i]);
      }
    }
    return out;
  }
  has(name: string): boolean {
    return this.#names.indexOf(__Headers_name(`${name}`)) >= 0;
  }
  set(name: string, value: string): void {
    const s = `${name}`;
    const v = __Headers_value(`${value}`);
    this.#replace(__Headers_name(s), v, true);
  }
  // drop every n from the list and, when put, put n with v where the
  // first n was or else at the end; set and delete run these steps
  // in this typed body because a body run through an any receiver
  // cannot store a string into the typed lists
  #replace(n: string, v: string, put: boolean): void {
    const names: string[] = [];
    const values: string[] = [];
    let found = !put;
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] !== n) {
        names.push(this.#names[i]);
        values.push(this.#values[i]);
      } else if (!found) {
        found = true;
        names.push(n);
        values.push(v);
      }
    }
    if (!found) {
      names.push(n);
      values.push(v);
    }
    if (put || names.length !== this.#names.length) {
      this.#names = names;
      this.#values = values;
      this.#combined = undefined;
    }
  }
"#;

/// The iteration and the static block of the full class.
const TAIL_FULL: &str = r#"  #pairs(): string[] {
    const cached = this.#combined;
    if (cached !== undefined) {
      return cached;
    }
    const sorted: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (sorted.indexOf(this.#names[i]) < 0) {
        sorted.push(this.#names[i]);
      }
    }
    sorted.sort();
    const out: string[] = [];
    for (let k = 0; k < sorted.length; k++) {
      const n = sorted[k];
      if (n === "set-cookie") {
        for (let i = 0; i < this.#names.length; i++) {
          if (this.#names[i] === n) {
            out.push(n);
            out.push(this.#values[i]);
          }
        }
      } else {
        out.push(n);
        out.push(this.#get(n) as string);
      }
    }
    this.#combined = out;
    return out;
  }
  forEach(callback: (value: string, key: string, parent: $HDR) => void, thisArg?: any): void {
    // the argument converts to a callback function before the list is
    // read; Reflect.apply throws the TypeError a value that is not
    // callable gets, and a typed callback folds the whole check away
    if (typeof callback !== "function") {
      Reflect.apply(callback, thisArg, []);
    }
    let pairs = this.#pairs();
    for (let i = 0; 2 * i < pairs.length; i++) {
      Reflect.apply(callback, thisArg, [pairs[2 * i + 1], pairs[2 * i], this]);
      pairs = this.#pairs();
    }
  }
  *entries() {
    for (let i = 0; 2 * i < this.#pairs().length; i++) {
      const pairs = this.#pairs();
      yield [pairs[2 * i], pairs[2 * i + 1]];
    }
  }
  *keys() {
    for (let i = 0; 2 * i < this.#pairs().length; i++) {
      yield this.#pairs()[2 * i];
    }
  }
  *values() {
    for (let i = 0; 2 * i < this.#pairs().length; i++) {
      yield this.#pairs()[2 * i + 1];
    }
  }
  // the static block makes this property entries itself (WebIDL §3.7.9)
  [Symbol.iterator]() {
    return this.entries();
  }
  static {
    for (const n of ["append", "delete", "get", "getSetCookie", "has", "set", "entries", "forEach", "keys", "values"]) {
      Reflect.defineProperty($HDR.prototype, n, { enumerable: true });
    }
    Reflect.defineProperty($HDR.prototype, Symbol.iterator, {
      value: $HDR.prototype.entries,
      writable: true,
      configurable: true,
    });
    Reflect.defineProperty($HDR.prototype, Symbol.toStringTag, {
      value: "Headers",
      configurable: true,
    });
  }
}
"#;

/// The class; `init` when some construction may hand it an `init`, the
/// lean class ([`super::fetch_demand`]) for a `lean` program.
pub(super) fn class_src(init: bool, lean: Option<&Lean>) -> String {
    let mut src = String::new();
    if lean.is_some() {
        src.push_str(lean::STR);
    }
    src.push_str(HEAD);
    src.push_str(if init { CTOR_INIT } else { CTOR_NONE });
    if init || lean.is_none() {
        src.push_str(PRIV_APPEND);
    }
    let Some(lean) = lean else {
        src.push_str(OPS_FULL);
        src.push_str(TAIL_FULL);
        return src;
    };
    lean::push_ops(&mut src, lean);
    src
}

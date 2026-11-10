//! The TypeScript the program gets for `Headers` ([`super::headers`]
//! decides when): the class, the name and value checks its operations
//! share, and the helper that converts a constructor `init`.

use super::fetch_demand::Lean;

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
class Headers {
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

/// The argument conversion of the lean class's operations: a call with
/// typed arguments hands it a string, a call through the any lane
/// anything.
const LEAN_STR: &str = r#"
function __Headers_str(v: any): string {
  if (typeof v === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  return String(v);
}
"#;

/// The operations of the lean class. Each converts its arguments before
/// it reads them, calls no string method on a field and no private
/// method, so its any-receiver twin reaches no string method and no
/// method of unknown name through the any lane. `append` is the one
/// the injected `fetch` calls; of the others the class has those the
/// program spells, by name.
const APPEND_LEAN: &str = r#"  append(name: string, value: string): void {
    const n0 = __Headers_str(name);
    const v = __Headers_value(__Headers_str(value));
    this.#names.push(__Headers_name(n0));
    this.#values.push(v);
    this.#combined = undefined;
  }
"#;

const DELETE_LEAN: &str = r#"  delete(name: string): void {
    const n = __Headers_name(__Headers_str(name));
    const names: string[] = [];
    const values: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] !== n) {
        names.push(this.#names[i]);
        values.push(this.#values[i]);
      }
    }
    if (names.length !== this.#names.length) {
      this.#names = names;
      this.#values = values;
      this.#combined = undefined;
    }
  }
"#;

const GET_LEAN: &str = r#"  get(name: string): string | null {
    const n = __Headers_name(__Headers_str(name));
    let out: string | null = null;
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        out = out === null ? this.#values[i] : out + ", " + this.#values[i];
      }
    }
    return out;
  }
"#;

const GET_SET_COOKIE_LEAN: &str = r#"  getSetCookie(): string[] {
    const out: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === "set-cookie") {
        out.push(this.#values[i]);
      }
    }
    return out;
  }
"#;

const HAS_LEAN: &str = r#"  has(name: string): boolean {
    const n = __Headers_name(__Headers_str(name));
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        return true;
      }
    }
    return false;
  }
"#;

const SET_LEAN: &str = r#"  set(name: string, value: string): void {
    const n0 = __Headers_str(name);
    const v = __Headers_value(__Headers_str(value));
    const n = __Headers_name(n0);
    const names: string[] = [];
    const values: string[] = [];
    let found = false;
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
    this.#names = names;
    this.#values = values;
    this.#combined = undefined;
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
  forEach(callback: (value: string, key: string, parent: Headers) => void, thisArg?: any): void {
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
      Reflect.defineProperty(Headers.prototype, n, { enumerable: true });
    }
    Reflect.defineProperty(Headers.prototype, Symbol.iterator, {
      value: Headers.prototype.entries,
      writable: true,
      configurable: true,
    });
    Reflect.defineProperty(Headers.prototype, Symbol.toStringTag, {
      value: "Headers",
      configurable: true,
    });
  }
}
"#;

/// The lean class's close: no iteration, no enumerable attributes, and
/// `@@toStringTag` an accessor.
const TAIL_LEAN: &str = r#"  get [Symbol.toStringTag](): string {
    return "Headers";
  }
}
"#;

/// The class; `init` when some construction may hand it an `init`, the
/// lean class ([`super::fetch_demand`]) for a `lean` program.
pub(super) fn class_src(init: bool, lean: Option<&Lean>) -> String {
    let mut src = String::new();
    if lean.is_some() {
        src.push_str(LEAN_STR);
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
    src.push_str(APPEND_LEAN);
    let ops = [
        ("delete", DELETE_LEAN),
        ("get", GET_LEAN),
        ("getSetCookie", GET_SET_COOKIE_LEAN),
        ("has", HAS_LEAN),
        ("set", SET_LEAN),
    ];
    for (name, op) in ops {
        if lean.spells(name) {
            src.push_str(op);
        }
    }
    src.push_str(TAIL_LEAN);
    src
}

/// The helper that converts a constructor `init` as WebIDL converts
/// `HeadersInit`, the union of `sequence<sequence<ByteString>>` and
/// `record<ByteString, ByteString>` (WebIDL §3.2.24): an object whose
/// `@@iterator` GetMethod finds is a sequence, iterated with that one
/// read, and each element a sequence converted element by element as
/// it is read; any other object is a record of its enumerable own keys,
/// each key converted and its value read and converted before the next
/// key; anything that is not an object is a TypeError. A ByteString is
/// ToString of the value (a symbol throws, §7.1.17) with no code unit
/// above 0xFF. The pairs' lengths are checked by the constructor, as
/// the fill steps check them (Fetch §5.2), after the whole conversion.
pub(super) const INIT_FN_SRC: &str = r#"
function __Headers_iter(obj: any, method: any): any {
  const iter: any = Reflect.apply(method, obj, []);
  if ((typeof iter !== "object" || iter === null) && typeof iter !== "function") {
    throw new TypeError("Result of the Symbol.iterator method is not an object");
  }
  return iter;
}
function __Headers_step(iter: any, next: any): any {
  const step: any = Reflect.apply(next, iter, []);
  if ((typeof step !== "object" || step === null) && typeof step !== "function") {
    throw new TypeError("Iterator result is not an object");
  }
  return step;
}
function __Headers_bytes(v: any): string {
  if (typeof v === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  const s = String(v);
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) > 255) {
      throw new TypeError("Cannot convert a string with a code unit above 255 to a ByteString");
    }
  }
  return s;
}
function __Headers_seq(obj: any, what: string): any {
  if ((typeof obj !== "object" || obj === null) && typeof obj !== "function") {
    throw new TypeError(what + " is not an iterable object");
  }
  const method: any = obj[Symbol.iterator];
  if (typeof method !== "function") {
    throw new TypeError(what + " is not an iterable object");
  }
  return method;
}
function __Headers_init(init: any): string[][] {
  if ((typeof init !== "object" || init === null) && typeof init !== "function") {
    throw new TypeError("The Headers init must be a sequence of pairs or a record");
  }
  const list: string[][] = [];
  const method: any = init[Symbol.iterator];
  if (method !== undefined && method !== null) {
    if (typeof method !== "function") {
      throw new TypeError("Symbol.iterator is not a function");
    }
    const iter: any = __Headers_iter(init, method);
    const next: any = iter.next;
    while (true) {
      const step: any = __Headers_step(iter, next);
      if (step.done) {
        break;
      }
      const pair: any = step.value;
      const inner: any = __Headers_iter(pair, __Headers_seq(pair, "A header pair"));
      const innerNext: any = inner.next;
      const strs: string[] = [];
      while (true) {
        const s: any = __Headers_step(inner, innerNext);
        if (s.done) {
          break;
        }
        strs.push(__Headers_bytes(s.value));
      }
      list.push(strs);
    }
  } else {
    const keys: any[] = Reflect.ownKeys(init);
    for (let i = 0; i < keys.length; i++) {
      const key: any = keys[i];
      const desc: any = Reflect.getOwnPropertyDescriptor(init, key);
      if (desc === undefined || !desc.enumerable) {
        continue;
      }
      const name = __Headers_bytes(key);
      list.push([name, __Headers_bytes(init[key])]);
    }
  }
  return list;
}
"#;

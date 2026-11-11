//! The text of the lean `Headers` class's operations
//! ([`super::super::fetch_demand`] says when a program gets it).

use super::super::fetch_demand::Lean;

/// The argument conversion of the lean class's operations: a call with
/// typed arguments hands it a string, a call through the any lane
/// anything.
pub(super) const STR: &str = r#"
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

/// The lean class's close: no iteration, no enumerable attributes, and
/// `@@toStringTag` an accessor.
const TAIL_LEAN: &str = r#"  get [Symbol.toStringTag](): string {
    return "Headers";
  }
}
"#;

/// The lean class's operations, of those it has only the ones `lean`
/// spells, and its close.
pub(super) fn push_ops(src: &mut String, lean: &Lean) {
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
}

//! The `FormData` interface (XMLHttpRequest Standard §5) as injected
//! TypeScript, declared as `$FD`.
//!
//! The entry list is two arrays, names and values, in the order the
//! entries were made. `append` and `set` take a string value, or a
//! `Blob` with an optional file name ("create an entry", §5.1): a Blob
//! that is no `File` becomes a `File` named `blob` over the same bytes,
//! and a given file name makes a `File` of that name; a `File` given
//! without one is kept as it is. A call with three arguments has only
//! the Blob overload, so a value that is no Blob is a TypeError. The
//! Blob branch ([`BLOB_ENTRY`]) is spliced in at `$BLOB_ENTRY` only for
//! a program that reads `Blob` or `File` (which then gets both); in any
//! other program no Blob can reach the list, and every value converts
//! as a string.
//!
//! The iterators read the list again at every step, so a change made
//! while iterating is seen by the steps after it (WebIDL §3.7.9). The
//! constructor takes no form: there is no document, so any argument but
//! `undefined` is the TypeError the `HTMLFormElement` conversion raises.

/// The class; `$BLOB_ENTRY` is [`BLOB_ENTRY`] or [`STRING_ENTRY`].
pub(super) const SRC: &str = r#"
function __FormData_entry(args: any[]): any {
$BLOB_ENTRY}
class $FD {
  #names: string[] = [];
  #values: any[] = [];
  constructor(form?: any) {
    if (form !== undefined) {
      throw new TypeError("FormData constructor: the form argument is not an HTMLFormElement");
    }
  }
  append(name: string, ...rest: any[]): void {
    __FormData_arity(1 + rest.length, "append");
    const value: any = __FormData_entry(rest);
    this.#names.push(String(name));
    this.#values.push(value);
  }
  set(name: string, ...rest: any[]): void {
    __FormData_arity(1 + rest.length, "set");
    const n: string = String(name);
    const value: any = __FormData_entry(rest);
    const at: number = this.#names.indexOf(n);
    if (at < 0) {
      this.#names.push(n);
      this.#values.push(value);
      return;
    }
    this.#values[at] = value;
    let k: number = at + 1;
    for (let i = at + 1; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        continue;
      }
      this.#names[k] = this.#names[i];
      this.#values[k] = this.#values[i];
      k++;
    }
    this.#names.length = k;
    this.#values.length = k;
  }
  delete(name: string): void {
    const n: string = String(name);
    let k: number = 0;
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        continue;
      }
      this.#names[k] = this.#names[i];
      this.#values[k] = this.#values[i];
      k++;
    }
    this.#names.length = k;
    this.#values.length = k;
  }
  get(name: string): any {
    const at: number = this.#names.indexOf(String(name));
    return at < 0 ? null : this.#values[at];
  }
  getAll(name: string): any[] {
    const n: string = String(name);
    const out: any[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        out.push(this.#values[i]);
      }
    }
    return out;
  }
  has(name: string): boolean {
    return this.#names.indexOf(String(name)) >= 0;
  }
  forEach(callback: (value: any, key: string, parent: $FD) => void, thisArg?: any): void {
    if (typeof callback !== "function") {
      Reflect.apply(callback, thisArg, []);
    }
    for (let i = 0; i < this.#names.length; i++) {
      Reflect.apply(callback, thisArg, [this.#values[i], this.#names[i], this]);
    }
  }
  *entries() {
    for (let i = 0; i < this.#names.length; i++) {
      yield [this.#names[i], this.#values[i]];
    }
  }
  *keys() {
    for (let i = 0; i < this.#names.length; i++) {
      yield this.#names[i];
    }
  }
  *values() {
    for (let i = 0; i < this.#names.length; i++) {
      yield this.#values[i];
    }
  }
  [Symbol.iterator]() {
    return this.entries();
  }
  static {
    for (const n of ["append", "delete", "get", "getAll", "has", "set", "entries", "forEach", "keys", "values"]) {
      Reflect.defineProperty($FD.prototype, n, { enumerable: true });
    }
    Reflect.defineProperty($FD.prototype, Symbol.iterator, {
      value: $FD.prototype.entries,
      writable: true,
      configurable: true,
    });
    Reflect.defineProperty($FD.prototype, Symbol.toStringTag, {
      value: "FormData",
      configurable: true,
    });
  }
}
function __FormData_arity(given: number, what: string): void {
  if (given < 2) {
    throw new TypeError("FormData." + what + ": 2 arguments required, but only " + given + " present");
  }
}
"#;

/// The entry of a program that reads `Blob` or `File` (`$Blob`,
/// `$File` the classes' names).
pub(super) const BLOB_ENTRY: &str = r#"  const value: any = args[0];
  if (args.length >= 2) {
    if (!(value instanceof $Blob)) {
      throw new TypeError("FormData: the value given with a file name is not a Blob");
    }
    return new $File([value], String(args[1]), { type: value.type });
  }
  if (value instanceof $File) {
    return value;
  }
  if (value instanceof $Blob) {
    return new $File([value], "blob", { type: value.type });
  }
  return String(value);
"#;

/// The entry of a program in which no Blob can be made.
pub(super) const STRING_ENTRY: &str = r#"  if (args.length >= 2) {
    throw new TypeError("FormData: the value given with a file name is not a Blob");
  }
  return String(args[0]);
"#;

//! The TypeScript the program gets for `URL` and `URLSearchParams`
//! ([`super::url`] decides which).
//!
//! A `URL` holds its href and nothing else. A program that never reads
//! `searchParams` gets the class that holds the href in a field of its
//! own; one that does gets the class that holds it in a box
//! (`__URLHref`) it shares with its `URLSearchParams`, so a change on
//! either side is the other's too without the two objects referring to
//! each other. That class has `searchParams` as a read-only field
//! rather than a getter, made with the URL, which `Object.keys` lists
//! where the interface has none.
//!
//! A `URLSearchParams` holds its name-value list as two arrays. One
//! that belongs to a URL reads the list again from the URL's query
//! whenever the href in the box is not the one it last read, which is
//! the list the URL Standard keeps: the query a URL setter writes,
//! parsed, or the list itself after a change made through the
//! `URLSearchParams`, which serializes it into the query.

/// The helper that resolves the constructor's input against its base.
pub(super) const HREF_FN_SRC: &str = r#"
function __URL_href(url: string, base: string | undefined, flags: number): string {
  return base === undefined
    ? __torajs_url_parse(url, "", flags)
    : __torajs_url_parse(url, base, flags + 1);
}
"#;

/// The attributes with a getter the part kernel answers and a setter
/// the set kernel runs, by the kernels' index of each.
const PARTS: [&str; 9] = [
    "protocol", "username", "password", "host", "hostname", "port", "pathname", "search", "hash",
];

/// The `URL` class; `boxed` when the program reads `searchParams`.
pub(super) fn url_class(boxed: bool) -> String {
    let href = if boxed { "this.#h.v" } else { "this.#href" };
    let mut src = String::from("class URL {\n");
    if boxed {
        // a field, not the interface's getter: a getter's answer reads
        // as the class's shape without its methods
        src.push_str(
            "  #h: __URLHref;\n  readonly searchParams: URLSearchParams;\n  \
             constructor(url: string, base?: string) {\n    \
             this.#h = __URLHref_of(__URL_href(url, base, 2));\n    \
             this.searchParams = new URLSearchParams(undefined, this.#h);\n  }\n",
        );
    } else {
        src.push_str(
            "  #href: string;\n  \
             constructor(url: string, base?: string) {\n    \
             this.#href = __URL_href(url, base, 2);\n  }\n",
        );
    }
    let accessor = |src: &mut String, name: &str, i: usize, get: &str| {
        src.push_str(&format!(
            "  get {name}(): string {{\n    return {get};\n  }}\n  \
             set {name}(value: string) {{\n    \
             {href} = __torajs_url_set({href}, {i}, value);\n  }}\n"
        ));
    };
    accessor(&mut src, "href", 10, href);
    src.push_str(&format!(
        "  get origin(): string {{\n    return __torajs_url_part({href}, 9);\n  }}\n"
    ));
    for (i, name) in PARTS.iter().enumerate() {
        accessor(
            &mut src,
            name,
            i,
            &format!("__torajs_url_part({href}, {i})"),
        );
    }
    src.push_str(&format!(
        "  toString(): string {{\n    return {href};\n  }}\n  \
         toJSON(): string {{\n    return {href};\n  }}\n"
    ));
    src.push_str(
        r#"  static canParse(url: string, base?: string): boolean {
    return __URL_href(url, base, 0) !== "";
  }
  static parse(url: string, base?: string): URL | null {
    if (__URL_href(url, base, 0) === "") {
      return null;
    }
    return new URL(url, base);
  }
}
"#,
    );
    src.push_str(&format!(
        "__torajs_url_inspect_install({});\n",
        u8::from(boxed)
    ));
    src
}

/// The box a `URL` shares with its `URLSearchParams`, and the
/// `URLSearchParams` class.
pub(super) const PARAMS_SRC: &str = r#"
class __URLHref {
  v: string;
  constructor(v: string) {
    this.v = v;
  }
}
function __URLHref_of(v: string): __URLHref {
  return new __URLHref(v);
}
class URLSearchParams {
  #names: string[];
  #values: string[];
  #h: __URLHref | undefined;
  #seen: string;
  constructor(init?: string, h?: __URLHref) {
    this.#names = [];
    this.#values = [];
    this.#h = h;
    this.#seen = "";
    if (init !== undefined) {
      this.#read(init.startsWith("?") ? init.slice(1) : init);
    }
  }
  #read(query: string): void {
    const names: string[] = [];
    const values: string[] = [];
    const seqs: string[] = query.split("&");
    let k = 0;
    while (k < seqs.length) {
      const seq = seqs[k];
      k++;
      if (seq === "") {
        continue;
      }
      const eq = seq.indexOf("=");
      if (eq < 0) {
        names.push(__torajs_url_form_decode(seq));
        values.push("");
      } else {
        names.push(__torajs_url_form_decode(seq.slice(0, eq)));
        values.push(__torajs_url_form_decode(seq.slice(eq + 1)));
      }
    }
    this.#names = names;
    this.#values = values;
  }
  #sync(): void {
    const h = this.#h;
    if (h !== undefined && h.v !== this.#seen) {
      this.#seen = h.v;
      this.#read(__torajs_url_part(h.v, 10));
    }
  }
  #update(): void {
    const h = this.#h;
    if (h !== undefined) {
      h.v = __torajs_url_set(h.v, 11, this.#serialize());
      this.#seen = h.v;
    }
  }
  #serialize(): string {
    let out = "";
    for (let i = 0; i < this.#names.length; i++) {
      if (i > 0) {
        out += "&";
      }
      out += __torajs_url_form_encode(this.#names[i]);
      out += "=";
      out += __torajs_url_form_encode(this.#values[i]);
    }
    return out;
  }
  get size(): number {
    this.#sync();
    return this.#names.length;
  }
  append(name: string, value: string): void {
    this.#sync();
    this.#names.push(name.toWellFormed());
    this.#values.push(value.toWellFormed());
    this.#update();
  }
  delete(name: string, value?: string): void {
    this.#sync();
    const n = name.toWellFormed();
    const v = value === undefined ? undefined : value.toWellFormed();
    const names: string[] = [];
    const values: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] !== n || (v !== undefined && this.#values[i] !== v)) {
        names.push(this.#names[i]);
        values.push(this.#values[i]);
      }
    }
    this.#names = names;
    this.#values = values;
    this.#update();
  }
  get(name: string): string | null {
    this.#sync();
    const n = name.toWellFormed();
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        return this.#values[i];
      }
    }
    return null;
  }
  getAll(name: string): string[] {
    this.#sync();
    const n = name.toWellFormed();
    const out: string[] = [];
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n) {
        out.push(this.#values[i]);
      }
    }
    return out;
  }
  has(name: string, value?: string): boolean {
    this.#sync();
    const n = name.toWellFormed();
    const v = value === undefined ? undefined : value.toWellFormed();
    for (let i = 0; i < this.#names.length; i++) {
      if (this.#names[i] === n && (v === undefined || this.#values[i] === v)) {
        return true;
      }
    }
    return false;
  }
  set(name: string, value: string): void {
    this.#sync();
    const n = name.toWellFormed();
    const v = value.toWellFormed();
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
    this.#update();
  }
  sort(): void {
    this.#sync();
    // a stable merge sort by code units, bottom up
    let names = this.#names;
    let values = this.#values;
    const n = names.length;
    for (let width = 1; width < n; width *= 2) {
      const nextNames: string[] = [];
      const nextValues: string[] = [];
      for (let lo = 0; lo < n; lo += 2 * width) {
        const mid = Math.min(lo + width, n);
        const hi = Math.min(lo + 2 * width, n);
        let a = lo;
        let b = mid;
        while (a < mid || b < hi) {
          if (b >= hi || (a < mid && !(names[b] < names[a]))) {
            nextNames.push(names[a]);
            nextValues.push(values[a]);
            a++;
          } else {
            nextNames.push(names[b]);
            nextValues.push(values[b]);
            b++;
          }
        }
      }
      names = nextNames;
      values = nextValues;
    }
    this.#names = names;
    this.#values = values;
    this.#update();
  }
  toString(): string {
    this.#sync();
    return this.#serialize();
  }
  forEach(callback: (value: string, key: string, parent: URLSearchParams) => void): void {
    this.#sync();
    for (let i = 0; i < this.#names.length; i++) {
      callback(this.#values[i], this.#names[i], this);
      this.#sync();
    }
  }
  *entries() {
    this.#sync();
    for (let i = 0; i < this.#names.length; i++) {
      yield [this.#names[i], this.#values[i]];
      this.#sync();
    }
  }
  *keys() {
    this.#sync();
    for (let i = 0; i < this.#names.length; i++) {
      yield this.#names[i];
      this.#sync();
    }
  }
  *values() {
    this.#sync();
    for (let i = 0; i < this.#names.length; i++) {
      yield this.#values[i];
      this.#sync();
    }
  }
  *[Symbol.iterator]() {
    this.#sync();
    for (let i = 0; i < this.#names.length; i++) {
      yield [this.#names[i], this.#values[i]];
      this.#sync();
    }
  }
}
__torajs_url_params_inspect_install();
"#;

/// The helper for an `init` whose list its type does not tell
/// ([`super::url_init`]): converts it as WebIDL converts the
/// constructor's union of a sequence of pairs, a record and a string,
/// and answers the string with the same list. Another
/// `URLSearchParams` is a sequence like any other, read through its
/// `@@iterator` whatever its `toString` answers. It reads no member of
/// an `any` by a computed key: such a read links the dynamic dispatch
/// of every class into the program, whether or not the helper is
/// called. So a record's members come from
/// `Object.entries`, and whether the object is a sequence is asked with
/// `in` rather than by reading its `@@iterator`; an object whose
/// `@@iterator` is present but undefined throws iterating rather than
/// reading as a record. A symbol has no string conversion (§7.1.17), so
/// one as the init, a member value, a pair element or an enumerable
/// own key throws.
pub(super) const INIT_FN_SRC: &str = r#"
function __URLSearchParams_init(init: any): string {
  if (init === undefined) {
    return "";
  }
  if (typeof init === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  if ((typeof init !== "object" || init === null) && typeof init !== "function") {
    return String(init);
  }
  const names: string[] = [];
  const values: string[] = [];
  if (Symbol.iterator in init) {
    const pairs: string[][] = [];
    for (const pair of init) {
      if ((typeof pair !== "object" || pair === null) && typeof pair !== "function") {
        throw new TypeError("Each query pair must be an iterable [name, value] tuple");
      }
      const strs: string[] = [];
      for (const s of pair) {
        if (typeof s === "symbol") {
          throw new TypeError("Cannot convert a Symbol value to a string");
        }
        strs.push(String(s));
      }
      pairs.push(strs);
    }
    for (let i = 0; i < pairs.length; i++) {
      if (pairs[i].length !== 2) {
        throw new TypeError("Each query pair must be an iterable [name, value] tuple");
      }
      names.push(pairs[i][0]);
      values.push(pairs[i][1]);
    }
  } else {
    const entries: any[] = Object.entries(init);
    for (let i = 0; i < entries.length; i++) {
      const value: any = entries[i][1];
      if (typeof value === "symbol") {
        throw new TypeError("Cannot convert a Symbol value to a string");
      }
      names.push(String(entries[i][0]));
      values.push(String(value));
    }
    const keys: any[] = Object.getOwnPropertySymbols(init);
    for (let i = 0; i < keys.length; i++) {
      const desc: any = Object.getOwnPropertyDescriptor(init, keys[i]);
      if (desc !== undefined && desc.enumerable) {
        throw new TypeError("Cannot convert a Symbol value to a string");
      }
    }
  }
  let out = "";
  for (let i = 0; i < names.length; i++) {
    if (i > 0) {
      out += "&";
    }
    out += __torajs_url_form_encode(names[i]);
    out += "=";
    out += __torajs_url_form_encode(values[i]);
  }
  return out;
}
"#;

/// What another `URLSearchParams` handed to the constructor reads as
/// ([`super::url_init`]): its `toString()` while what the instance
/// resolves `@@iterator` and `toString` to are still the class's own
/// methods, which then answer the same list; otherwise the helper
/// iterates it. The class's own methods are read off a fresh instance
/// as the class is defined, before any of the program runs, so a later
/// write to the prototype or to an instance, a reparented instance or
/// a subclass's override, however it is spelled, is told apart when
/// the argument is read. They are kept in an instance of a class of
/// their own: a global whose type is `any` is not visible to a
/// function's body. The function binds no local, whose name would
/// count as a read of a program's top-level binding of that name.
pub(super) const FROM_FN_SRC: &str = r#"
class __URLSearchParamsOwn {
  iter: any;
  str: any;
  constructor(o: any) {
    this.iter = o[Symbol.iterator];
    this.str = o.toString;
  }
}
const __URLSearchParams_own = new __URLSearchParamsOwn(new URLSearchParams());
function __URLSearchParams_from(p: URLSearchParams): string {
  return (p as any)[Symbol.iterator] === __URLSearchParams_own.iter &&
    (p as any).toString === __URLSearchParams_own.str
    ? p.toString()
    : __URLSearchParams_init(p);
}
"#;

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

/// The `URL` class, declared as `name`; `boxed` when the program reads
/// `searchParams`, with `params` the name `URLSearchParams` is declared
/// as.
pub(super) fn url_class(boxed: bool, name: &str, params: &str) -> String {
    let href = if boxed { "this.#h.v" } else { "this.#href" };
    let mut src = format!("class {name} {{\n");
    if boxed {
        // a field, not the interface's getter: a getter's answer reads
        // as the class's shape without its methods
        src.push_str(&format!(
            "  #h: __URLHref;\n  readonly searchParams: {params};\n  \
             constructor(url: string, base?: string) {{\n    \
             this.#h = __URLHref_of(__URL_href(url, base, 2));\n    \
             this.searchParams = new {params}(undefined, this.#h);\n  }}\n",
        ));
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
    src.push_str(&format!(
        r#"  static canParse(url: string, base?: string): boolean {{
    return __URL_href(url, base, 0) !== "";
  }}
  static parse(url: string, base?: string): {name} | null {{
    if (__URL_href(url, base, 0) === "") {{
      return null;
    }}
    return new {name}(url, base);
  }}
}}
"#,
    ));
    src.push_str(&format!(
        "__torajs_url_inspect_install({});\n",
        u8::from(boxed)
    ));
    src
}

/// The box a `URL` shares with its `URLSearchParams`, and the
/// `URLSearchParams` class, declared as `name`.
pub(super) fn params_src(name: &str) -> String {
    (PARAMS_SRC.replace("class URLSearchParams {", &format!("class {name} {{")))
        .replace("parent: URLSearchParams)", &format!("parent: {name})"))
}

const PARAMS_SRC: &str = r#"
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

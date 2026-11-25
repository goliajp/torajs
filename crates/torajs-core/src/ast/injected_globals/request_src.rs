//! The TypeScript the program gets for `Request` (Fetch Standard §5.4;
//! [`super::inject_request`] decides when): the class and its body
//! readers, after the conversion of a `RequestInit`
//! ([`super::request_init_src`]).
//!
//! The constructor runs the standard's steps on the converted members.
//! There is no environment: a relative URL (input or referrer) has no
//! base and is a `TypeError`, a referrer URL is kept as parsed (no
//! origin to compare it with), and `window` must be `null`. The headers
//! have the `none` guard, so no forbidden request-header is dropped. A
//! body is kept as bytes ([`super::request_body_src`]): `body` (a
//! stream) throws a `TypeError` saying it is not supported yet when
//! there is one, as `formData()` rejects; `blob()` types the blob with
//! the `Content-Type` header as a Blob's type keeps it (lowercased).
//! `$REQ` is the name the class is declared as; `$S` is the program's
//! `AbortSignal` class, whose `signal` lines ([`SIGNAL_FIELD`] and the
//! others) come only with it.

/// The class's fields and constructor.
const HEAD: &str = r#"class $REQ {
  #url: string = "";
  #method: string = "GET";
  #headers: Headers = new Headers();
  #body: Uint8Array | null = null;
  #used: boolean = false;
  #mode: string = "cors";
  #credentials: string = "same-origin";
  #cache: string = "default";
  #redirect: string = "follow";
  #referrer: string = "client";
  #referrerPolicy: string = "";
  #integrity: string = "";
  #keepalive: boolean = false;
$SIGNAL_FIELD  constructor(input: any, init: any = undefined) {
    let from: $REQ | null = null;
    let url = "";
    if (input instanceof $REQ) {
      from = input;
    } else {
      url = `${input}`;
    }
    const o = __Request_init(init);
    if (from === null) {
      this.#url = __Request_url(url, "input");
    } else {
      this.#take(from);
    }
    this.#apply(o);
$SIGNAL_SET    const inputBody: Uint8Array | null = from === null ? null : from.#body;
    if ((o.body !== undefined && o.body !== null) || inputBody !== null) {
      if (this.#method === "GET" || this.#method === "HEAD") {
        throw new TypeError("Request with GET/HEAD method cannot have body.");
      }
    }
    if (o.body !== undefined && o.body !== null) {
      const b: __Request_Body = o.body;
      this.#body = b.bytes;
      if (b.type !== "" && !this.#headers.has("content-type")) {
        this.#headers.append("content-type", b.type);
      }
    } else if (from !== null && inputBody !== null) {
      if (from.#used) {
        throw new TypeError("Cannot construct a Request with a Request whose body is already used");
      }
      this.#body = inputBody;
      from.#used = true;
    }
  }
  #take(r: $REQ): void {
    this.#url = r.#url;
    this.#method = r.#method;
    this.#headers = new Headers(r.#headers);
    this.#mode = r.#mode;
    this.#credentials = r.#credentials;
    this.#cache = r.#cache;
    this.#redirect = r.#redirect;
    this.#referrer = r.#referrer;
    this.#referrerPolicy = r.#referrerPolicy;
    this.#integrity = r.#integrity;
    this.#keepalive = r.#keepalive;
  }
  #apply(o: __Request_Init): void {
    if (o.some) {
      this.#referrer = "client";
      this.#referrerPolicy = "";
    }
    if (o.referrer !== undefined) {
      const rf: string = o.referrer;
      if (rf === "") {
        this.#referrer = "no-referrer";
      } else {
        const href = __Request_url(rf, "referrer");
        this.#referrer = href === "about:client" ? "client" : href;
      }
    }
    if (o.referrerPolicy !== undefined) {
      this.#referrerPolicy = o.referrerPolicy;
    }
    if (o.mode === "navigate") {
      throw new TypeError("Request mode cannot be \"navigate\"");
    }
    if (o.mode !== undefined) {
      this.#mode = o.mode;
    }
    if (o.credentials !== undefined) {
      this.#credentials = o.credentials;
    }
    if (o.cache !== undefined) {
      this.#cache = o.cache;
    }
    if (this.#cache === "only-if-cached" && this.#mode !== "same-origin") {
      throw new TypeError("Request cache \"only-if-cached\" requires mode \"same-origin\"");
    }
    if (o.redirect !== undefined) {
      this.#redirect = o.redirect;
    }
    if (o.integrity !== undefined) {
      this.#integrity = o.integrity;
    }
    if (o.keepalive !== undefined) {
      this.#keepalive = o.keepalive;
    }
    if (o.method !== undefined) {
      this.#method = __Request_method(o.method);
    }
    if (o.some) {
      const h: any = o.headers !== undefined ? o.headers : this.#headers;
      this.#headers = new Headers(h);
    }
    if (this.#mode === "no-cors" && this.#method !== "GET" && this.#method !== "HEAD" && this.#method !== "POST") {
      throw new TypeError("Request method \"" + this.#method + "\" is not allowed in no-cors mode");
    }
  }
"#;

/// The `signal` lines of a program with an `AbortSignal` class (`$S`).
const SIGNAL_FIELD: &str = "  #signal: $S;\n";
const SIGNAL_SET: &str = r#"    const signals: $S[] = [];
    if (o.signal !== undefined) {
      if (o.signal !== null) {
        signals.push(o.signal);
      }
    } else if (from !== null) {
      signals.push(from.#signal);
    }
    this.#signal = $S.any(signals);
"#;
const SIGNAL_GET: &str = "  get signal(): $S {\n    return this.#signal;\n  }\n";
const SIGNAL_CLONE: &str = "    c.#signal = $S.any([this.#signal]);\n";

/// The attributes, `clone` and the body readers.
const MEMBERS: &str = r#"  get method(): string {
    return this.#method;
  }
  get url(): string {
    return this.#url;
  }
  get headers(): Headers {
    return this.#headers;
  }
  get destination(): string {
    return "";
  }
  get referrer(): string {
    if (this.#referrer === "no-referrer") {
      return "";
    }
    return this.#referrer === "client" ? "about:client" : this.#referrer;
  }
  get referrerPolicy(): string {
    return this.#referrerPolicy;
  }
  get mode(): string {
    return this.#mode;
  }
  get credentials(): string {
    return this.#credentials;
  }
  get cache(): string {
    return this.#cache;
  }
  get redirect(): string {
    return this.#redirect;
  }
  get integrity(): string {
    return this.#integrity;
  }
  get keepalive(): boolean {
    return this.#keepalive;
  }
  get isReloadNavigation(): boolean {
    return false;
  }
  get isHistoryNavigation(): boolean {
    return false;
  }
$SIGNAL_GET  get duplex(): string {
    return "half";
  }
  clone(): $REQ {
    if (this.#used) {
      throw new TypeError("Body already used");
    }
    const c = new $REQ(this.#url);
    c.#take(this);
    c.#body = this.#body;
$SIGNAL_CLONE    return c;
  }
  get body(): any {
    if (this.#body === null) {
      return null;
    }
    throw new TypeError("Request.body is not supported yet: it needs streams");
  }
  get bodyUsed(): boolean {
    return this.#used;
  }
  #bytes(): Uint8Array {
    const b = this.#body;
    if (b === null) {
      return new Uint8Array(0);
    }
    this.#used = true;
    return b;
  }
  arrayBuffer(): Promise<ArrayBuffer> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    const b = this.#bytes();
    const out = new ArrayBuffer(b.length);
    new Uint8Array(out).set(b);
    return Promise.resolve(out);
  }
$BLOB_READER  bytes(): Promise<Uint8Array> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    return Promise.resolve(new Uint8Array(this.#bytes()));
  }
  formData(): Promise<any> {
    return Promise.reject(new TypeError("Request.formData() is not supported yet"));
  }
  json(): Promise<any> {
    return this.text().then((t: string): any => JSON.parse(t));
  }
  text(): Promise<string> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    return Promise.resolve(__torajs_text_decode(this.#bytes(), new Uint8Array(6), 0));
  }
  static {
    for (const n of ["method", "url", "headers", "destination", "referrer", "referrerPolicy", "mode", "credentials", "cache", "redirect", "integrity", "keepalive", "isReloadNavigation", "isHistoryNavigation", $SIGNAL_NAME"duplex", "clone", "body", "bodyUsed", "arrayBuffer", "blob", "bytes", "formData", "json", "text"]) {
      Reflect.defineProperty($REQ.prototype, n, { enumerable: true });
    }
    Reflect.defineProperty($REQ.prototype, Symbol.toStringTag, {
      value: "Request",
      configurable: true,
    });
  }
}
"#;

/// The classes the program has, which decide the lines spliced in.
pub(super) struct Has<'a> {
    pub signal: Option<&'a str>,
    pub blob: bool,
    pub params: Option<&'a str>,
    pub form: Option<&'a str>,
}

/// The helpers and the class for a program that has the classes `has`
/// names.
pub(super) fn src(has: &Has) -> String {
    use super::request_body_src as body;
    use super::request_init_src::{INIT, NO_SIGNAL_TYPE, SIGNAL_TYPE};
    let mut out = body::src(has.blob, has.params, has.form);
    out.push_str(INIT);
    out.push_str(HEAD);
    out.push_str(MEMBERS);
    out = out.replace("$BLOB_READER", body::reader(has.blob));
    let lines = [
        ("$SIGNAL_TYPE", SIGNAL_TYPE, NO_SIGNAL_TYPE),
        ("$SIGNAL_FIELD", SIGNAL_FIELD, ""),
        ("$SIGNAL_SET", SIGNAL_SET, ""),
        ("$SIGNAL_GET", SIGNAL_GET, ""),
        ("$SIGNAL_CLONE", SIGNAL_CLONE, ""),
        ("$SIGNAL_NAME", "\"signal\", ", ""),
    ];
    for (at, with, without) in lines {
        out = out.replace(at, if has.signal.is_some() { with } else { without });
    }
    if let Some(s) = has.signal {
        out = out.replace("$S", s);
    }
    out
}

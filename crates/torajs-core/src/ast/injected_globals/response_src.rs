//! The TypeScript the program gets for `Response` ([`super::response`]
//! decides when): the class, the conversions its constructor shares
//! with `fetch`, and the hand-off through which `fetch` builds one from
//! a response string the fetch kernel answers.
//!
//! A `Response` keeps its body as a whole string: `body` (a stream) is
//! not modelled, and reading it from a response that has a body throws
//! a `TypeError` saying so, as do `arrayBuffer`, `blob`, `bytes`,
//! `formData` and `Response.redirect`; `arrayBuffer`, `blob` and
//! `bytes` of a body still arriving read it first, so that an abort
//! rejects them with the signal's reason. A body other than a string, a
//! `BufferSource`, a `Blob`, a `FormData` or a stream converts to a
//! string, as WebIDL's `USVString` member of `BodyInit` converts it;
//! those named are refused the same way. The headers of a response a
//! request answered are not guarded against changes.
//!
//! The lean class ([`super::fetch_demand`]) is the one only `fetch`
//! constructs: its constructor takes the parts `fetch` parked alone,
//! and it has no `json`, `clone`, statics or enumerable attributes, its
//! `@@toStringTag` an accessor rather than the data property, which
//! only a program reading the descriptor could tell apart; of its
//! attributes and body readers it has those the program spells.

use super::fetch_demand::Lean;

/// What both classes use: the null body statuses.
const COMMON: &str = r#"
function __Response_null_body(status: number): boolean {
  return status === 101 || status === 103 || status === 204 || status === 205 || status === 304;
}
"#;

/// The full class takes the parts of a response as a hidden third
/// argument; `__Response_fetched` is how `fetch` builds one.
const FROM_FULL: &str = r#"class __Response_Raw {
  status: number;
  statusText: string;
  headers: Headers;
  body: string;
  hasBody: boolean;
  url: string;
  redirected: boolean;
  type: string;
  constructor(status: number, statusText: string, headers: Headers, body: string, hasBody: boolean, url: string, redirected: boolean, type: string) {
    this.status = status;
    this.statusText = statusText;
    this.headers = headers;
    this.body = body;
    this.hasBody = hasBody;
    this.url = url;
    this.redirected = redirected;
    this.type = type;
  }
}
function __Response_from(raw: __Response_Raw): Response {
  return new Response(null, undefined, raw);
}
function __Response_fetched(status: number, statusText: string, headers: Headers, body: string, hasBody: boolean, url: string, redirected: boolean): Response {
  return __Response_from(new __Response_Raw(status, statusText, headers, body, hasBody, url, redirected, "default"));
}
"#;

/// The lean class's constructor takes no argument, so `fetch` parks
/// the parts where it takes them before anything else can run.
const FROM_LEAN: &str = r#"let __Response_parked = false;
let __Response_p_status = 0;
let __Response_p_statusText = "";
let __Response_p_headers: Headers = new Headers();
let __Response_p_body = "";
let __Response_p_hasBody = false;
let __Response_p_url = "";
let __Response_p_redirected = false;
function __Response_fetched(status: number, statusText: string, headers: Headers, body: string, hasBody: boolean, url: string, redirected: boolean): Response {
  __Response_parked = true;
  __Response_p_status = status;
  __Response_p_statusText = statusText;
  __Response_p_headers = headers;
  __Response_p_body = body;
  __Response_p_hasBody = hasBody;
  __Response_p_url = url;
  __Response_p_redirected = redirected;
  return new Response();
}
"#;

/// The conversions of a constructor `init` and body, which the full
/// `fetch` shares.
const CONVERSIONS: &str = r#"
// WebIDL ByteString: ToString, then no code unit above 0xFF
function __Response_bytes(v: any): string {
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
// a reason phrase: HTAB, SP, VCHAR or obs-text
function __Response_reason(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (!(c === 9 || (c >= 32 && c !== 127))) {
      return false;
    }
  }
  return true;
}
// WebIDL unsigned short: ToNumber, truncated, modulo 2^16
function __Response_ushort(v: any): number {
  const n: number = +v;
  if (!isFinite(n)) {
    return 0;
  }
  const m = Math.trunc(n) % 65536;
  return m < 0 ? m + 65536 : m + 0;
}
// a BodyInit as [string, content type], [] for none
function __Response_body(b: any): string[] {
  if (b === null || b === undefined) {
    return [];
  }
  if (typeof b === "object" || typeof b === "function") {
    const tag: any = b[Symbol.toStringTag];
    if (typeof tag === "string" && [
      "ArrayBuffer", "SharedArrayBuffer", "DataView", "Int8Array", "Uint8Array",
      "Uint8ClampedArray", "Int16Array", "Uint16Array", "Int32Array", "Uint32Array",
      "Float16Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array",
      "Blob", "File", "FormData", "ReadableStream",
    ].indexOf(tag) >= 0) {
      throw new TypeError("A " + tag + " body is not supported yet");
    }
  } else if (typeof b === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  return [String(b), "text/plain;charset=UTF-8"];
}
// the content type a body implies, unless one is set; a function, so
// no method of a class calls a method on a local holding a Headers
function __Response_default_type(headers: Headers, type: string): void {
  if (!headers.has("content-type")) {
    headers.append("content-type", type);
  }
}
"#;

/// The class's opening and its fields.
const HEAD: &str = r#"class Response {
  #status: number = 200;
  #statusText: string = "";
  #headers: Headers = new Headers();
  #body: string = "";
  #hasBody: boolean = false;
  #used: boolean = false;
  #url: string = "";
  #redirected: boolean = false;
  #type: string = "default";
"#;

/// Takes the parts `fetch` parked for the lean class.
const TAKE_LEAN: &str = r#"  constructor() {
    if (!__Response_parked) {
      throw new TypeError("Illegal constructor");
    }
    __Response_parked = false;
    this.#status = __Response_p_status;
    this.#statusText = __Response_p_statusText;
    this.#headers = __Response_p_headers;
    this.#body = __Response_p_body;
    this.#hasBody = __Response_p_hasBody;
    this.#url = __Response_p_url;
    this.#redirected = __Response_p_redirected;
  }
"#;

/// Takes the parts the full `__Response_from` passes.
const TAKE_FULL: &str = r#"  constructor(body: any = null, init: any = undefined, raw: any = undefined) {
    if (raw instanceof __Response_Raw) {
      const r: __Response_Raw = raw;
      this.#status = r.status;
      this.#statusText = r.statusText;
      this.#headers = r.headers;
      this.#body = r.body;
      this.#hasBody = r.hasBody;
      this.#url = r.url;
      this.#redirected = r.redirected;
      this.#type = r.type;
      return;
    }
"#;

/// The rest of the full constructor, which validates its `init` as
/// the Fetch Standard does.
const CTOR_FULL: &str = r#"    const b = __Response_body(body);
    let status = 200;
    let statusText = "";
    if (init !== undefined && init !== null) {
      if (typeof init !== "object" && typeof init !== "function") {
        throw new TypeError("The Response init must be an object");
      }
      const h: any = init.headers;
      if (h !== undefined) {
        this.#headers = new Headers(h);
      }
      const s: any = init.status;
      if (s !== undefined) {
        status = __Response_ushort(s);
      }
      const t: any = init.statusText;
      if (t !== undefined) {
        statusText = __Response_bytes(t);
      }
    }
    if (status < 200 || status > 599) {
      throw new RangeError("The status provided (" + status + ") is outside the range [200, 599]");
    }
    if (!__Response_reason(statusText)) {
      throw new TypeError("Invalid statusText: \"" + statusText + "\"");
    }
    this.#status = status;
    this.#statusText = statusText;
    if (b.length > 0) {
      this.#adopt(b[0], b[1]);
    }
  }
  #adopt(body: string, type: string): void {
    if (__Response_null_body(this.#status)) {
      throw new TypeError("A Response with a null body status (" + this.#status + ") cannot have a body");
    }
    this.#body = body;
    this.#hasBody = true;
    if (!this.#headers.has("content-type")) {
      this.#headers.append("content-type", type);
    }
  }
"#;

/// The attributes and the body readers both classes have.
/// The lean class has those of them the program spells, by name.
const MEMBERS: [(&str, &str); 14] = [
    (
        "type",
        "  get type(): string {\n    return this.#type;\n  }\n",
    ),
    ("url", "  get url(): string {\n    return this.#url;\n  }\n"),
    (
        "redirected",
        "  get redirected(): boolean {\n    return this.#redirected;\n  }\n",
    ),
    (
        "status",
        "  get status(): number {\n    return this.#status;\n  }\n",
    ),
    (
        "ok",
        "  get ok(): boolean {\n    return this.#status >= 200 && this.#status <= 299;\n  }\n",
    ),
    (
        "statusText",
        "  get statusText(): string {\n    return this.#statusText;\n  }\n",
    ),
    (
        "headers",
        "  get headers(): Headers {\n    return this.#headers;\n  }\n",
    ),
    (
        "body",
        r#"  get body(): any {
    if (!this.#hasBody) {
      return null;
    }
    throw new TypeError("Response.body is not supported yet: it needs streams");
  }
"#,
    ),
    (
        "bodyUsed",
        "  get bodyUsed(): boolean {\n    return this.#used;\n  }\n",
    ),
    (
        "text",
        r#"  text(): Promise<string> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    if (this.#hasBody) {
      this.#used = true;
    }
    return Promise.resolve(this.#body);
  }
"#,
    ),
    (
        "arrayBuffer",
        "  arrayBuffer(): Promise<any> {\n    return Promise.reject(new TypeError(\"Response.arrayBuffer() is not supported yet\"));\n  }\n",
    ),
    (
        "blob",
        "  blob(): Promise<any> {\n    return Promise.reject(new TypeError(\"Response.blob() is not supported yet\"));\n  }\n",
    ),
    (
        "bytes",
        "  bytes(): Promise<any> {\n    return Promise.reject(new TypeError(\"Response.bytes() is not supported yet\"));\n  }\n",
    ),
    (
        "formData",
        "  formData(): Promise<any> {\n    return Promise.reject(new TypeError(\"Response.formData() is not supported yet\"));\n  }\n",
    ),
];

/// The members only the full class has, and its close.
const TAIL_FULL: &str = r#"  clone(): Response {
    if (this.#used) {
      throw new TypeError("Body already used");
    }
    const raw = new __Response_Raw(this.#status, this.#statusText, new Headers(this.#headers), this.#body, this.#hasBody, this.#url, this.#redirected, this.#type);
    return __Response_from(raw);
  }
  json(): Promise<any> {
    return this.text().then((t: string): any => JSON.parse(t));
  }
  static error(): Response {
    const raw = new __Response_Raw(0, "", new Headers(), "", false, "", false, "error");
    return __Response_from(raw);
  }
  static json(data: any, init: any = undefined): Response {
    const s: any = JSON.stringify(data);
    if (s === undefined) {
      throw new TypeError("Value is not JSON serializable");
    }
    const r = new Response(null, init);
    if (__Response_null_body(r.status)) {
      throw new TypeError("A Response with a null body status (" + r.status + ") cannot have a body");
    }
    const headers = r.headers;
    __Response_default_type(headers, "application/json");
    const raw = new __Response_Raw(r.status, r.statusText, headers, s, true, "", false, "default");
    return __Response_from(raw);
  }
  static redirect(url: any, status: any = undefined): Response {
    throw new TypeError("Response.redirect() is not supported yet");
  }
  static {
    for (const n of ["type", "url", "redirected", "status", "ok", "statusText", "headers", "body", "bodyUsed", "clone", "arrayBuffer", "blob", "bytes", "formData", "json", "text"]) {
      Reflect.defineProperty(Response.prototype, n, { enumerable: true });
    }
    for (const n of ["error", "json", "redirect"]) {
      Reflect.defineProperty(Response, n, { enumerable: true });
    }
    Reflect.defineProperty(Response.prototype, Symbol.toStringTag, {
      value: "Response",
      configurable: true,
    });
  }
}
"#;

/// `text` of the full class when an abortable `fetch` hands some of
/// its responses a body still arriving: a promise of its own on it each
/// call, so that reads (and a clone's reads) are not one object and one
/// the program leaves unhandled rejects unhandled.
const TEXT_PENDING: &str = r#"  text(): Promise<string> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    if (this.#hasBody) {
      this.#used = true;
    }
    if (this.#pending !== null) {
      const p: Promise<string> = this.#pending;
      return p.then((t: string): string => t);
    }
    return Promise.resolve(this.#body);
  }
  #pending: any = null;
  static __pend(r: Response, body: Promise<string>): void {
    r.#pending = body;
  }
  // the readers of bytes: a body still arriving is read, so that an
  // abort rejects with the signal's reason; the bytes are not modelled
  #unmodelled(name: string): Promise<any> {
    const e = new TypeError("Response." + name + "() is not supported yet");
    if (this.#pending === null) {
      return Promise.reject(e);
    }
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    if (this.#hasBody) {
      this.#used = true;
    }
    const p: Promise<string> = this.#pending;
    return p.then((t: string): any => {
      throw e;
    });
  }
"#;

/// The readers of bytes of the full class with [`TEXT_PENDING`].
const BYTES_PENDING: [(&str, &str); 3] = [
    (
        "arrayBuffer",
        "  arrayBuffer(): Promise<any> {\n    return this.#unmodelled(\"arrayBuffer\");\n  }\n",
    ),
    (
        "blob",
        "  blob(): Promise<any> {\n    return this.#unmodelled(\"blob\");\n  }\n",
    ),
    (
        "bytes",
        "  bytes(): Promise<any> {\n    return this.#unmodelled(\"bytes\");\n  }\n",
    ),
];

/// The full class's `clone` as [`TAIL_FULL`] spells it, and with the
/// body still arriving shared by the clone.
const CLONE: &str = "    return __Response_from(raw);
  }
  json()";
const CLONE_PENDING: &str = "    const c = __Response_from(raw);
    c.#pending = this.#pending;
    return c;
  }
  json()";

/// The lean class's close.
const TAIL_LEAN: &str = r#"  get [Symbol.toStringTag](): string {
    return "Response";
  }
}
"#;

/// The helpers and the class; the lean class for a `lean` program.
/// `pends` when the injected `fetch` is abortable, so that a response
/// it answers may have a body still arriving (full class only).
pub(super) fn src(lean: Option<&Lean>, pends: bool) -> String {
    debug_assert!(!(pends && lean.is_some()));
    let Some(lean) = lean else {
        let mut out = [COMMON, FROM_FULL, CONVERSIONS, HEAD, TAKE_FULL, CTOR_FULL].concat();
        for (name, member) in MEMBERS {
            let reader = BYTES_PENDING.iter().find(|m| m.0 == name);
            out.push_str(match (pends, reader) {
                (true, _) if name == "text" => TEXT_PENDING,
                (true, Some(m)) => m.1,
                _ => member,
            });
        }
        if pends {
            debug_assert!(TAIL_FULL.contains(CLONE));
            out.push_str(&TAIL_FULL.replace(CLONE, CLONE_PENDING));
        } else {
            out.push_str(TAIL_FULL);
        }
        return out;
    };
    let mut out = String::from(COMMON);
    out.push_str(&without_headers(FROM_LEAN, lean));
    out.push_str(&without_headers(HEAD, lean));
    out.push_str(&without_headers(TAKE_LEAN, lean));
    for (name, member) in MEMBERS {
        if lean.spells(name) {
            out.push_str(member);
        }
    }
    out.push_str(TAIL_LEAN);
    out
}

/// `part` of the lean class, less the `#headers` field, its parking and
/// the parameter that hands it over when the program never reads a
/// response's `headers` (then the program needs no `Headers` at all).
fn without_headers(part: &str, lean: &Lean) -> String {
    if lean.spells("headers") {
        return part.to_string();
    }
    let kept = part
        .lines()
        .filter(|l| !l.contains("__Response_p_headers") && !l.starts_with("  #headers:"));
    let mut out: String = kept.flat_map(|l| [l, "\n"]).collect();
    out = out.replace("headers: Headers, ", "");
    out
}

#[cfg(test)]
mod tests {
    use super::{BYTES_PENDING, CLONE, CLONE_PENDING, TEXT_PENDING, src};

    #[test]
    fn an_abortable_fetch_gets_the_pending_clone_and_text() {
        let out = src(None, true);
        assert!(out.contains(CLONE_PENDING));
        assert!(!out.contains(CLONE));
        assert!(out.contains(TEXT_PENDING));
        for (name, reader) in BYTES_PENDING {
            assert!(out.contains(reader), "{name}");
            let plain = format!("  {name}(): Promise<any> {{\n    return Promise.reject");
            assert!(!out.contains(&plain), "{name}");
        }
    }

    #[test]
    fn a_fetch_without_signal_keeps_the_class() {
        let out = src(None, false);
        assert!(out.contains(CLONE));
        assert!(!out.contains("#pending"));
        assert!(!out.contains("#unmodelled"));
    }
}

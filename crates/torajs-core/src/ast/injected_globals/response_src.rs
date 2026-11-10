//! The TypeScript the program gets for `Response` ([`super::response`]
//! decides when): the class, the conversions its constructor shares
//! with `fetch`, and the reading of a response string the fetch kernel
//! answers (`torajs-fetch`'s `exchange` writes it).
//!
//! A `Response` keeps its body as a whole string: `body` (a stream) is
//! not modelled, and reading it from a response that has a body throws
//! a `TypeError` saying so, as do `arrayBuffer`, `blob`, `bytes`,
//! `formData` and `Response.redirect`. A body other than a string, a
//! `BufferSource`, a `Blob`, a `FormData` or a stream converts to a
//! string, as WebIDL's `USVString` member of `BodyInit` converts it;
//! those named are refused the same way. The headers of a response a
//! request answered are not guarded against changes.

/// The helpers and the class.
pub(super) const SRC: &str = r#"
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
function __Response_null_body(status: number): boolean {
  return status === 101 || status === 103 || status === 204 || status === 205 || status === 304;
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
class __Response_Raw {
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
class Response {
  #status: number = 200;
  #statusText: string = "";
  #headers: Headers = new Headers();
  #body: string = "";
  #hasBody: boolean = false;
  #used: boolean = false;
  #url: string = "";
  #redirected: boolean = false;
  #type: string = "default";
  constructor(body: any = null, init: any = undefined, raw: any = undefined) {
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
    const b = __Response_body(body);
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
  get type(): string {
    return this.#type;
  }
  get url(): string {
    return this.#url;
  }
  get redirected(): boolean {
    return this.#redirected;
  }
  get status(): number {
    return this.#status;
  }
  get ok(): boolean {
    return this.#status >= 200 && this.#status <= 299;
  }
  get statusText(): string {
    return this.#statusText;
  }
  get headers(): Headers {
    return this.#headers;
  }
  get body(): any {
    if (!this.#hasBody) {
      return null;
    }
    throw new TypeError("Response.body is not supported yet: it needs streams");
  }
  get bodyUsed(): boolean {
    return this.#used;
  }
  clone(): Response {
    if (this.#used) {
      throw new TypeError("Body already used");
    }
    const raw = new __Response_Raw(this.#status, this.#statusText, new Headers(this.#headers), this.#body, this.#hasBody, this.#url, this.#redirected, this.#type);
    return new Response(null, undefined, raw);
  }
  text(): Promise<string> {
    if (this.#used) {
      return Promise.reject(new TypeError("Body already used"));
    }
    if (this.#hasBody) {
      this.#used = true;
    }
    return Promise.resolve(this.#body);
  }
  json(): Promise<any> {
    return this.text().then((t: string): any => JSON.parse(t));
  }
  arrayBuffer(): Promise<any> {
    return Promise.reject(new TypeError("Response.arrayBuffer() is not supported yet"));
  }
  blob(): Promise<any> {
    return Promise.reject(new TypeError("Response.blob() is not supported yet"));
  }
  bytes(): Promise<any> {
    return Promise.reject(new TypeError("Response.bytes() is not supported yet"));
  }
  formData(): Promise<any> {
    return Promise.reject(new TypeError("Response.formData() is not supported yet"));
  }
  static error(): Response {
    const raw = new __Response_Raw(0, "", new Headers(), "", false, "", false, "error");
    return new Response(null, undefined, raw);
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
    return new Response(null, undefined, raw);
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

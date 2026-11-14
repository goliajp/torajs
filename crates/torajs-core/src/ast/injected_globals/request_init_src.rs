//! The conversion of a `RequestInit` ([`super::request_src`] has the
//! class): the members convert in the order WebIDL converts a
//! dictionary (lexicographic), each enumeration refusing a value
//! outside it, and `__Request_init` answers them for the constructor's
//! steps, with the method and URL checks those steps run.

/// The converted members of an `init`, `undefined` where absent.
pub(super) const INIT: &str = r#"
class __Request_Init {
  some: boolean = false;
  body: any = undefined;
  cache: any = undefined;
  credentials: any = undefined;
  headers: any = undefined;
  integrity: any = undefined;
  keepalive: any = undefined;
  method: any = undefined;
  mode: any = undefined;
  redirect: any = undefined;
  referrer: any = undefined;
  referrerPolicy: any = undefined;
  signal: any = undefined;
}
function __Request_enum(v: any, values: string[], what: string): string {
  const s = `${v}`;
  if (values.indexOf(s) < 0) {
    throw new TypeError("The provided value '" + s + "' is not a valid enum value of type " + what + ".");
  }
  return s;
}
function __Request_init(init: any): __Request_Init {
  const o = new __Request_Init();
  if (init === undefined || init === null) {
    return o;
  }
  if (typeof init !== "object" && typeof init !== "function") {
    throw new TypeError("The Request init must be an object");
  }
  const b: any = init.body;
  if (b !== undefined) {
    o.body = b === null ? null : __Request_extract(b);
  }
  const c: any = init.cache;
  if (c !== undefined) {
    o.cache = __Request_enum(c, ["default", "no-store", "reload", "no-cache", "force-cache", "only-if-cached"], "RequestCache");
  }
  const cr: any = init.credentials;
  if (cr !== undefined) {
    o.credentials = __Request_enum(cr, ["omit", "same-origin", "include"], "RequestCredentials");
  }
  const d: any = init.duplex;
  if (d !== undefined) {
    __Request_enum(d, ["half"], "RequestDuplex");
  }
  const h: any = init.headers;
  if (h !== undefined) {
    o.headers = new Headers(h);
  }
  const i: any = init.integrity;
  if (i !== undefined) {
    o.integrity = `${i}`;
  }
  const k: any = init.keepalive;
  if (k !== undefined) {
    o.keepalive = !!k;
  }
  const m: any = init.method;
  if (m !== undefined) {
    o.method = `${m}`;
  }
  const mo: any = init.mode;
  if (mo !== undefined) {
    o.mode = __Request_enum(mo, ["navigate", "same-origin", "no-cors", "cors"], "RequestMode");
  }
  const p: any = init.priority;
  if (p !== undefined) {
    __Request_enum(p, ["high", "low", "auto"], "RequestPriority");
  }
  const r: any = init.redirect;
  if (r !== undefined) {
    o.redirect = __Request_enum(r, ["follow", "error", "manual"], "RequestRedirect");
  }
  const rf: any = init.referrer;
  if (rf !== undefined) {
    o.referrer = `${rf}`;
  }
  const rp: any = init.referrerPolicy;
  if (rp !== undefined) {
    o.referrerPolicy = __Request_enum(rp, ["", "no-referrer", "no-referrer-when-downgrade", "same-origin", "origin", "strict-origin", "origin-when-cross-origin", "strict-origin-when-cross-origin", "unsafe-url"], "ReferrerPolicy");
  }
  o.signal = init.signal;
$SIGNAL_TYPE  const w: any = init.window;
  if (w !== undefined && w !== null) {
    throw new TypeError("The Request init's window must be null");
  }
  o.some = b !== undefined || c !== undefined || cr !== undefined || d !== undefined
    || h !== undefined || i !== undefined || k !== undefined || m !== undefined
    || mo !== undefined || p !== undefined || r !== undefined || rf !== undefined
    || rp !== undefined || o.signal !== undefined || w !== undefined;
  return o;
}
// a method: a token, the forbidden ones refused, the standard ones
// upper-cased
function __Request_method(m: string): string {
  let ok = m.length > 0;
  for (let i = 0; ok && i < m.length; i++) {
    const c = m.charCodeAt(i);
    ok = (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57)
      || "!#$%&'*+-.^_`|~".indexOf(m.charAt(i)) >= 0;
  }
  if (!ok) {
    throw new TypeError("Invalid HTTP method: \"" + m + "\"");
  }
  const u = m.toUpperCase();
  if (u === "CONNECT" || u === "TRACE" || u === "TRACK") {
    throw new TypeError("Forbidden HTTP method: \"" + m + "\"");
  }
  if (u === "DELETE" || u === "GET" || u === "HEAD" || u === "OPTIONS" || u === "POST" || u === "PUT") {
    return u;
  }
  return m;
}
// a URL with no base; one with credentials is refused
function __Request_url(s: string, what: string): string {
  const href = __torajs_url_parse(s, "", 2);
  if (what === "input" && (__torajs_url_part(href, 1) !== "" || __torajs_url_part(href, 2) !== "")) {
    throw new TypeError("Request cannot be constructed from a URL that includes credentials: " + s);
  }
  return href;
}
"#;

/// The `init.signal` conversion when the program has no `AbortSignal`:
/// no value can be one.
pub(super) const NO_SIGNAL_TYPE: &str = r#"  if (o.signal !== undefined && o.signal !== null) {
    throw new TypeError("signal is not of type AbortSignal.");
  }
"#;

/// The `init.signal` conversion against the program's `AbortSignal`.
pub(super) const SIGNAL_TYPE: &str = r#"  if (o.signal !== undefined && o.signal !== null && !(o.signal instanceof $S)) {
    throw new TypeError("signal is not of type AbortSignal.");
  }
"#;

//! The TypeScript the program gets for `fetch` ([`super::inject_fetch`]
//! decides when and how it is bound): the function, the conversion of
//! its arguments into the request the kernel sends, and the reading of
//! the response string the kernel answers (`torajs-fetch`'s `exchange`
//! writes it) into a `Response`.
//!
//! The arguments convert as WebIDL converts them, and a conversion that
//! throws rejects the promise instead (a promise-returning operation).
//! A `Request` input is refused with a `TypeError` saying it is not
//! supported yet, and so is a `redirect` other than `"follow"`. A
//! `signal` converts as WebIDL's `AbortSignal?` does; one already
//! aborted rejects with its reason once the request is built (Fetch
//! §5.1 fetch(), step 3), and one that is not makes the request
//! abortable ([`signal`]). The
//! other `RequestInit` members a server-side fetch has no use for are
//! not read.

use super::fetch_direct::{ANY, ANY_INPUT, DIRECT};
use crate::ssa_lower_call_class_synth::fetch::KERNEL;

mod signal;

/// The `signal` conversion when the program has no `AbortSignal`: no
/// value can be one.
const NO_SIGNAL_TYPE: &str = r#"    if (signal !== undefined && signal !== null) {
      throw new TypeError("signal is not of type AbortSignal.");
    }
"#;

/// The `signal` conversion against the injected `AbortSignal` (`$S`).
const SIGNAL_TYPE: &str = r#"    if (signal !== undefined && signal !== null && !(signal instanceof $S)) {
      throw new TypeError("signal is not of type AbortSignal.");
    }
"#;

/// The built request's signal: aborted rejects with its reason, else
/// it is left for the function ([`signal`]).
const SIGNAL_ABORTED: &str = r#"  if (signal !== undefined && signal !== null) {
    if (signal.aborted) {
      throw signal.reason;
    }
    __fetch_signal = signal;
  }
"#;

/// [`HELPERS`] with the `signal` steps for a program whose injected
/// `AbortSignal` class is `signal`, if it has one.
fn helpers(signal: Option<&str>) -> String {
    match signal {
        Some(class) => [signal::SLOT, HELPERS]
            .concat()
            .replace("$SIGNAL_TYPE", &SIGNAL_TYPE.replace("$S", class))
            .replace("$SIGNAL_ABORTED", SIGNAL_ABORTED),
        None => HELPERS
            .replace("$SIGNAL_TYPE", NO_SIGNAL_TYPE)
            .replace("$SIGNAL_ABORTED", ""),
    }
}

/// The helpers the function calls, declared ahead of it.
const HELPERS: &str = r#"
// a method: a token, the forbidden ones refused, the standard ones
// upper-cased
function __fetch_method(v: any): string {
  const m = __Response_bytes(v);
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
// [url, method, header lines, body, "1" when there is a body]
function __fetch_request(input: any, init: any): string[] {
  if ((typeof input === "object" && input !== null) && input[Symbol.toStringTag] === "Request") {
    throw new TypeError("fetch of a Request is not supported yet");
  }
  if (typeof input === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  const url = String(input);
  let method = "GET";
  let headers = new Headers();
  let body: string[] = [];
  let signal: any = undefined;
  if (init !== undefined && init !== null) {
    if (typeof init !== "object" && typeof init !== "function") {
      throw new TypeError("The fetch init must be an object");
    }
    const b: any = init.body;
    if (b !== undefined) {
      body = __Response_body(b);
    }
    const h: any = init.headers;
    if (h !== undefined) {
      headers = new Headers(h);
    }
    const m: any = init.method;
    if (m !== undefined) {
      method = __fetch_method(m);
    }
    const r: any = init.redirect;
    if (r !== undefined && String(r) !== "follow") {
      throw new TypeError("fetch redirect \"" + String(r) + "\" is not supported yet");
    }
    signal = init.signal;
$SIGNAL_TYPE  }
  if (body.length > 0 && (method === "GET" || method === "HEAD")) {
    throw new TypeError("Request with a GET or HEAD method cannot have a body");
  }
$SIGNAL_ABORTED  if (body.length > 0 && !headers.has("content-type")) {
    headers.append("content-type", body[1]);
  }
  const lines: string[] = [];
  headers.forEach((value: string, name: string) => {
    lines.push(name + ": " + value + "\n");
  });
  const sent = body.length > 0;
  return [url, method, lines.join(""), sent ? body[0] : "", sent ? "1" : ""];
}
"#;

/// The typed request helper a literal `init` is handed to
/// ([`super::fetch_init`]): the members arrive as strings, so each
/// conversion is the check alone, and one that fails answers a rejected
/// promise with the `TypeError` the value `fetch` throws, in the same
/// order (the headers, a value before its name, then the method, then a
/// body on GET or HEAD).
const WITH: &str = r#"
// a tchar (RFC 9110 §5.6.2)
function __fetch_tchar(c: number): boolean {
  return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || (c >= 48 && c <= 57)
    || (c < 127 && "!#$%&'*+-.^_`|~".indexOf(String.fromCharCode(c)) >= 0);
}
function __fetch_token(s: string): boolean {
  let ok = s.length > 0;
  for (let i = 0; ok && i < s.length; i++) {
    ok = __fetch_tchar(s.charCodeAt(i));
  }
  return ok;
}
function __fetch_ws(c: number): boolean {
  return c === 32 || c === 9 || c === 10 || c === 13;
}
// a header value with its leading and trailing whitespace removed
function __fetch_trim(v: string): string {
  let lo = 0;
  let hi = v.length;
  while (lo < hi && __fetch_ws(v.charCodeAt(lo))) {
    lo++;
  }
  while (hi > lo && __fetch_ws(v.charCodeAt(hi - 1))) {
    hi--;
  }
  return lo === 0 && hi === v.length ? v : v.slice(lo, hi);
}
// a value with, once trimmed, no NUL, LF or CR
function __fetch_value_ok(v: string): boolean {
  const t = __fetch_trim(v);
  for (let i = 0; i < t.length; i++) {
    const c = t.charCodeAt(i);
    if (c === 0 || c === 10 || c === 13) {
      return false;
    }
  }
  return true;
}
function __fetch_bytes_ok(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) > 255) {
      return false;
    }
  }
  return true;
}
// the header lines, sorted by name, the values of a name but
// set-cookie combined
function __fetch_lines(names: string[], values: string[]): string {
  const sorted: string[] = [];
  for (let i = 0; i < names.length; i++) {
    if (sorted.indexOf(names[i]) < 0) {
      sorted.push(names[i]);
    }
  }
  sorted.sort();
  let out = "";
  for (let k = 0; k < sorted.length; k++) {
    const n = sorted[k];
    let combined = "";
    let first = true;
    for (let i = 0; i < names.length; i++) {
      if (names[i] !== n) {
        continue;
      }
      if (n === "set-cookie") {
        out += n + ": " + values[i] + "\n";
      } else {
        combined = first ? values[i] : combined + ", " + values[i];
        first = false;
      }
    }
    if (n !== "set-cookie") {
      out += n + ": " + combined + "\n";
    }
  }
  return out;
}
function __fetch_with(input: string, method: string, names: string[], values: string[], body: string, hasBody: boolean): Promise<Response> {
  const ns: string[] = [];
  const vs: string[] = [];
  let typed = false;
  // the record converts every key and value before the list is filled
  for (let i = 0; i < names.length; i++) {
    if (!__fetch_bytes_ok(names[i]) || !__fetch_bytes_ok(values[i])) {
      return Promise.reject(new TypeError("Cannot convert a string with a code unit above 255 to a ByteString"));
    }
  }
  for (let i = 0; i < names.length; i++) {
    if (!__fetch_value_ok(values[i])) {
      return Promise.reject(new TypeError("Invalid header value: \"" + values[i] + "\""));
    }
    if (!__fetch_token(names[i])) {
      return Promise.reject(new TypeError("Invalid header name: \"" + names[i] + "\""));
    }
    const n = names[i].toLowerCase();
    typed = typed || n === "content-type";
    ns.push(n);
    vs.push(__fetch_trim(values[i]));
  }
  if (!__fetch_bytes_ok(method)) {
    return Promise.reject(new TypeError("Cannot convert a string with a code unit above 255 to a ByteString"));
  }
  if (!__fetch_token(method)) {
    return Promise.reject(new TypeError("Invalid HTTP method: \"" + method + "\""));
  }
  const u = method.toUpperCase();
  if (u === "CONNECT" || u === "TRACE" || u === "TRACK") {
    return Promise.reject(new TypeError("Forbidden HTTP method: \"" + method + "\""));
  }
  const standard = u === "DELETE" || u === "GET" || u === "HEAD" || u === "OPTIONS" || u === "POST" || u === "PUT";
  const m = standard ? u : method;
  if (hasBody && (m === "GET" || m === "HEAD")) {
    return Promise.reject(new TypeError("Request with a GET or HEAD method cannot have a body"));
  }
  if (hasBody && !typed) {
    ns.push("content-type");
    vs.push("text/plain;charset=UTF-8");
  }
  return KERNEL(input, m, __fetch_lines(ns, vs), body, hasBody ? 1 : 0).THEN;
}
"#;

/// Reads the response string of the fetch kernel: status, redirects
/// followed, header count, url and reason phrase a line each, a
/// `name:value` line per header, then the body.
const RESPONSE: &str = r#"
function __fetch_response(raw: string): Response {
  let at = raw.indexOf("\n");
  const status = Number(raw.slice(0, at));
  let next = raw.indexOf("\n", at + 1);
  const redirected = raw.slice(at + 1, next) !== "0";
  at = next;
  next = raw.indexOf("\n", at + 1);
  const count = Number(raw.slice(at + 1, next));
  at = next;
  next = raw.indexOf("\n", at + 1);
  const url = raw.slice(at + 1, next);
  at = next;
  next = raw.indexOf("\n", at + 1);
  const statusText = raw.slice(at + 1, next);
"#;

/// Reads the header lines into the response's `Headers`.
const HEADERS_READ: &str = r#"  const headers = new Headers();
  for (let i = 0; i < count; i++) {
    at = next;
    next = raw.indexOf("\n", at + 1);
    const line = raw.slice(at + 1, next);
    const colon = line.indexOf(":");
    headers.append(line.slice(0, colon), line.slice(colon + 1));
  }
"#;

/// Passes over the header lines, for a lean response with no `headers`.
const HEADERS_SKIP: &str = r#"  for (let i = 0; i < count; i++) {
    next = raw.indexOf("\n", next + 1);
  }
"#;

/// The body and the response.
const RESPONSE_TAIL: &str = r#"  const hasBody = !__Response_null_body(status);
  const body = hasBody ? raw.slice(next + 1) : "";
"#;

/// The input conversion of the lean `fetch`, which takes no `init`.
const URL: &str = r#"
function __fetch_url(input: any): string {
  if (typeof input === "symbol") {
    throw new TypeError("Cannot convert a Symbol value to a string");
  }
  return String(input);
}
"#;

/// How the injected function is bound and called.
#[derive(Clone, Copy)]
pub(super) enum Shape {
    /// `fetch` itself, a value the program may read, write or call with
    /// anything: it takes `any` and converts.
    Value,
    /// Every `fetch` of the program is a direct call, retargeted to
    /// [`DIRECT`], which takes a string input; the hand-over sends a
    /// call with a literal `init` to [`WITH`] (`with_init` when some
    /// call has one) and the other calls to the helpers that take
    /// `any`, injected only once a check asked for them
    /// ([`super::fetch_direct`]).
    Direct {
        any_input: bool,
        any: bool,
        with_init: bool,
    },
}

/// The helpers, then the function as `install` spells it: a
/// declaration, or the assignment of a function expression. The lean
/// `fetch` ([`super::fetch_demand`]) converts its input alone and sends
/// a GET with no headers; `headers` when its response keeps the headers
/// it was answered with (the full one always does).
pub(super) fn src(
    lean: bool,
    headers: bool,
    signal: Option<&str>,
    shape: Shape,
    install: impl FnOnce(&str) -> String,
) -> String {
    let mut out = String::new();
    let function = match shape {
        Shape::Value if lean => {
            out.push_str(URL);
            input_fn("fetch")
        }
        Shape::Value => {
            out.push_str(&helpers(signal));
            full_fn("fetch", " = undefined", signal)
        }
        Shape::Direct {
            any_input,
            any,
            with_init,
        } => {
            if with_init {
                out.push_str(&WITH.replace("KERNEL", KERNEL).replace("THEN", then()));
            }
            // the lean one's program spells no `Request`, so the input
            // conversion alone is the full one's for it
            let full = any || (any_input && !lean);
            if full {
                out.push_str(&helpers(signal));
                out.push_str(&full_fn(ANY, "", signal));
            }
            if any_input && full {
                out.push_str(&format!(
                    "function {ANY_INPUT}(input: any): Promise<Response> {{
  return {ANY}(input, undefined);
}}
"
                ));
            } else if any_input {
                out.push_str(URL);
                out.push_str(&input_fn(ANY_INPUT));
            }
            // a string converts to itself, so nothing here throws
            format!(
                "function {DIRECT}(input: string): Promise<Response> {{
  return {KERNEL}(input, \"GET\", \"\", \"\", 0).{};
}}",
                then()
            )
        }
    };
    out.push_str(RESPONSE);
    out.push_str(if headers { HEADERS_READ } else { HEADERS_SKIP });
    out.push_str(RESPONSE_TAIL);
    let h = if headers { "headers, " } else { "" };
    out.push_str(&format!(
        "  return __Response_fetched(status, statusText, {h}body, hasBody, url, redirected);\n}}\n"
    ));
    out.push_str(&install(&function));
    out
}

/// The reading of the string the kernel settles.
fn then() -> &'static str {
    // the kernel settles a string whatever the handler's parameter
    // says; `String` keeps the reading of it on the typed lane
    "then((raw: string): Response => __fetch_response(String(raw)))"
}

/// The function `name` that converts any input and sends a GET with no
/// headers.
fn input_fn(name: &str) -> String {
    format!(
        "function {name}(input: any): Promise<Response> {{
  let url = \"\";
  try {{
    url = __fetch_url(input);
  }} catch (e) {{
    return Promise.reject(e);
  }}
  return {KERNEL}(url, \"GET\", \"\", \"\", 0).{};
}}
",
        then()
    )
}

/// The function `name` that converts any input and any `init`, whose
/// `init` has the initializer `default`.
fn full_fn(name: &str, default: &str, signal: Option<&str>) -> String {
    if let Some(class) = signal {
        return signal::full_fn(name, default, class, then());
    }
    format!(
        "function {name}(input: any, init: any{default}): Promise<Response> {{
  let req: string[];
  try {{
    req = __fetch_request(input, init);
  }} catch (e) {{
    return Promise.reject(e);
  }}
  const url = req[0];
  const sent = req[4] === \"1\" ? 1 : 0;
  return {KERNEL}(url, req[1], req[2], req[3], sent).{};
}}
",
        then()
    )
}

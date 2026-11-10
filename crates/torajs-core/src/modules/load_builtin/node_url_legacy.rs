//! The source of the built-in `url` module, part two: the legacy `Url`
//! object, `parse(url, parseQueryString, slashesDenoteHost)` and the
//! object form of `format`, Node's `url.parse` algorithm as it stands.
//! `resolve` and `resolveObject` are not provided (part one).
//! The first `parse` prints Node's `DEP0169` deprecation warning to
//! stderr as `[DEP0169] DeprecationWarning: message`, without Node's
//! process id. A query parsed into an object is decoded the way
//! `application/x-www-form-urlencoded` is, which is what Node's
//! `querystring.parse` answers for every input but a lone surrogate.
//! A hostname that is not ASCII, or has a label starting with `xn--`,
//! needs IDNA processing, which the parser does not do: `parse` throws
//! the `TypeError` the `URL` constructor throws for such a domain.

pub(super) const SRC: &str = r##"
const __url_host_re = /^\/\/[^@/]+@[^@/]+/;
const __url_simple_path_re = /^(\/\/?(?!\/)[^?\s]*)(\?[^\s]*)?$/;
const __url_forbidden_host_re = /[\0\t\n\r #%/:<>?@[\\\]^|]/;
const __url_forbidden_host_v6_re = /[\0\t\n\r #%/<>?@\\^|]/;
const __url_slashed: string[] = ["http", "https", "ftp", "gopher", "file", "ws", "wss"];
// the characters a parsed path, query and hash get escaped
const __url_auto_escape = "\t\n\r \"'<>\\^`{|}";

function __url_is_slashed(p: string): boolean {
  return __url_slashed.includes(p.endsWith(":") ? p.slice(0, -1) : p);
}

function __url_is_js(p: string): boolean {
  return p === "javascript" || p === "javascript:";
}

// the length of the protocol `/^[a-z0-9.+-]+:/i` matches at the start
// of `s`, 0 for none
function __url_protocol_len(s: string): number {
  let i = 0;
  for (; i < s.length; i++) {
    const c = s.charCodeAt(i);
    const letter = (c | 0x20) >= 97 && (c | 0x20) <= 122;
    if (!letter && !(c >= 48 && c <= 57) && c !== 0x2e && c !== 0x2b && c !== 0x2d) break;
  }
  return i > 0 && s.charCodeAt(i) === 58 ? i + 1 : 0;
}

// where the port `/:[0-9]*$/` matches at the end of `host`, -1 for none
function __url_port_at(host: string): number {
  let i = host.length;
  while (i > 0 && host.charCodeAt(i - 1) >= 48 && host.charCodeAt(i - 1) <= 57) i--;
  return i > 0 && host.charCodeAt(i - 1) === 58 ? i - 1 : -1;
}

function __url_is_ipv6(h: string): boolean {
  return h.charCodeAt(0) === 91 && h.charCodeAt(h.length - 1) === 93;
}

// an object, not a `let`: a program that never parses drops it
const __url_parse_warned = { done: false };

export class Url {
  protocol: string | null = null;
  slashes: boolean | null = null;
  auth: string | null = null;
  host: string | null = null;
  port: string | null = null;
  hostname: string | null = null;
  hash: string | null = null;
  search: string | null = null;
  query: any = null;
  pathname: string | null = null;
  path: string | null = null;
  href: string | null = null;
  parse(url: string, parseQueryString?: boolean, slashesDenoteHost?: boolean): Url {
    __url_parse_into(this, url, parseQueryString === true, slashesDenoteHost === true);
    return this;
  }
  format(): string {
    return __url_format_object(this);
  }
  resolve(relative: string): string {
    throw __url_not_implemented("resolve");
  }
  resolveObject(relative: any): any {
    throw __url_not_implemented("resolveObject");
  }
}

export function parse(url: string, parseQueryString?: boolean, slashesDenoteHost?: boolean): Url {
  if (!__url_parse_warned.done) {
    __url_parse_warned.done = true;
    process.stderr.write(
      "[DEP0169] DeprecationWarning: `url.parse()` behavior is not standardized and prone to errors " +
        "that have security implications. Use the WHATWG URL API instead. CVEs are not issued for " +
        "`url.parse()` vulnerabilities.\n",
    );
  }
  const u = new Url();
  __url_parse_into(u, url, parseQueryString === true, slashesDenoteHost === true);
  return u;
}

// `querystring.parse` with its defaults: `&`, `=` and at most 1000 keys
function __url_query_object(qs: string): any {
  const obj: any = Object.create(null);
  if (qs.length === 0) return obj;
  let keys = 0;
  let start = 0;
  while (start <= qs.length) {
    let end = qs.indexOf("&", start);
    if (end < 0) end = qs.length;
    const pair = qs.slice(start, end);
    start = end + 1;
    if (pair.length === 0) continue;
    if (++keys > 1000) break;
    const eq = pair.indexOf("=");
    const k = __torajs_url_form_decode(eq < 0 ? pair : pair.slice(0, eq));
    const v = eq < 0 ? "" : __torajs_url_form_decode(pair.slice(eq + 1));
    const cur = obj[k];
    if (cur === undefined) obj[k] = v;
    else if (Array.isArray(cur)) cur.push(v);
    else obj[k] = [cur, v];
  }
  return obj;
}

// the input trimmed of leading and trailing whitespace, and whether it
// has a `#` or an `@` before its first `?` or `#`; backslashes before
// those become slashes
function __url_trim(url: string): { rest: string; hasHash: boolean; hasAt: boolean } {
  let start = 0;
  let end = url.length;
  const ws = (c: number) => c < 33 || c === 0xa0 || c === 0xfeff;
  while (start < end && ws(url.charCodeAt(start))) start++;
  while (end > start && ws(url.charCodeAt(end - 1))) end--;
  let rest = "";
  let hasHash = false;
  let hasAt = false;
  let split = false;
  for (let i = start; i < end; i++) {
    const c = url.charAt(i);
    if (!split) {
      if (c === "@") hasAt = true;
      else if (c === "#" || c === "?") {
        split = true;
        if (c === "#") hasHash = true;
      } else if (c === "\\") {
        rest += "/";
        continue;
      }
    } else if (c === "#") hasHash = true;
    rest += c;
  }
  return { rest, hasHash, hasAt };
}

function __url_parse_into(self: Url, url: string, pqs: boolean, sdh: boolean): void {
  if (typeof url !== "string")
    throw new CodedTypeError('The "url" argument must be of type string.' + __url_received(url), "ERR_INVALID_ARG_TYPE");
  const trimmed = __url_trim(url);
  let rest = trimmed.rest;
  if (!sdh && !trimmed.hasHash && !trimmed.hasAt) {
    // the pattern's first group runs to the first `?`, the second from it
    if (__url_simple_path_re.test(rest)) {
      self.path = rest;
      self.href = rest;
      const q = rest.indexOf("?");
      self.pathname = q < 0 ? rest : rest.slice(0, q);
      const search = q < 0 ? "" : rest.slice(q);
      if (search !== "") {
        self.search = search;
        self.query = pqs ? __url_query_object(search.slice(1)) : search.slice(1);
      } else if (pqs) {
        self.search = null;
        self.query = Object.create(null);
      }
      return;
    }
  }
  const protoLen = __url_protocol_len(rest);
  // "" for no protocol
  let proto = "";
  // the host test below reads the protocol as spelled
  let spelled = "";
  if (protoLen > 0) {
    spelled = rest.slice(0, protoLen);
    proto = spelled.toLowerCase();
    self.protocol = proto;
    rest = rest.slice(spelled.length);
  }
  let slashes = false;
  if (sdh || proto !== "" || __url_host_re.test(rest)) {
    slashes = rest.startsWith("//");
    if (slashes && !__url_is_js(proto)) {
      rest = rest.slice(2);
      self.slashes = true;
    }
  }
  if (!__url_is_js(proto) && (slashes || (proto !== "" && !__url_is_slashed(spelled)))) {
    rest = __url_parse_host(self, rest, url);
  }
  __url_parse_path(self, rest, proto, pqs);
  self.href = __url_format_object(self);
}

// the authority at the start of `rest`, into `self`; answers what
// follows it
function __url_parse_host(self: Url, rest: string, url: string): string {
  let hostEnd = -1;
  let atSign = -1;
  let nonHost = -1;
  for (let i = 0; i < rest.length && hostEnd === -1; ++i) {
    const c = rest.charAt(i);
    if (c === "\t" || c === "\n" || c === "\r") {
      rest = rest.slice(0, i) + rest.slice(i + 1);
      i -= 1;
    } else if (" \"%';<>\\^`{|}".includes(c)) {
      if (nonHost === -1) nonHost = i;
    } else if (c === "#" || c === "/" || c === "?") {
      if (nonHost === -1) nonHost = i;
      hostEnd = i;
    } else if (c === "@") {
      atSign = i;
      nonHost = -1;
    }
  }
  let start = 0;
  if (atSign !== -1) {
    self.auth = decodeURIComponent(rest.slice(0, atSign));
    start = atSign + 1;
  }
  let host = "";
  if (nonHost === -1) {
    host = rest.slice(start);
    rest = "";
  } else {
    host = rest.slice(start, nonHost);
    rest = rest.slice(nonHost);
  }
  const portAt = __url_port_at(host);
  if (portAt >= 0) {
    if (portAt + 1 < host.length) self.port = host.slice(portAt + 1);
    host = host.slice(0, portAt);
  }
  let hostname = host;
  const ipv6 = __url_is_ipv6(hostname);
  if (!ipv6) {
    for (let i = 0; i < hostname.length; ++i) {
      const c = hostname.charAt(i);
      if (c === ":")
        throw new CodedTypeError("The argument 'url' " + url + ". Received 'Invalid port in url'", "ERR_INVALID_ARG_VALUE");
      if (c === "/" || c === "\\" || c === "#" || c === "?") {
        rest = "/" + hostname.slice(i) + rest;
        hostname = hostname.slice(0, i);
        break;
      }
    }
  }
  hostname = hostname.length > 255 ? "" : hostname.toLowerCase();
  if (hostname !== "") {
    if (ipv6) {
      if (__url_forbidden_host_v6_re.test(hostname)) throw new CodedTypeError("Invalid URL", "ERR_INVALID_URL");
    } else {
      __url_ascii_host(hostname);
      if (__url_forbidden_host_re.test(hostname)) throw new CodedTypeError("Invalid URL", "ERR_INVALID_URL");
    }
  }
  self.host = hostname + (self.port !== null && self.port !== "" ? ":" + self.port : "");
  self.hostname = hostname;
  if (ipv6) {
    self.hostname = hostname.slice(1, -1);
    if (rest[0] !== "/") rest = "/" + rest;
  }
  return rest;
}

// a hostname IDNA leaves as it is; any other is undecided
function __url_ascii_host(hostname: string): void {
  let ascii = true;
  for (let i = 0; i < hostname.length; i++) {
    if (hostname.charCodeAt(i) >= 0x7f) ascii = false;
  }
  if (!ascii || hostname.startsWith("xn--") || hostname.includes(".xn--"))
    throw new TypeError("Invalid URL: international domain names are not supported yet");
}

// the path, query and hash in `rest`, into `self`
function __url_parse_path(self: Url, rest: string, proto: string, pqs: boolean): void {
  if (!__url_is_js(proto)) {
    let escaped = "";
    for (const c of rest) {
      escaped += __url_auto_escape.includes(c) ? "%" + c.charCodeAt(0).toString(16).toUpperCase().padStart(2, "0") : c;
    }
    rest = escaped;
  }
  const hashIdx = rest.indexOf("#");
  if (hashIdx !== -1) self.hash = rest.slice(hashIdx);
  const qIdx = rest.indexOf("?");
  const questionIdx = hashIdx !== -1 && qIdx > hashIdx ? -1 : qIdx;
  if (questionIdx !== -1) {
    const qEnd = hashIdx === -1 ? rest.length : hashIdx;
    self.search = rest.slice(questionIdx, qEnd);
    const query = rest.slice(questionIdx + 1, qEnd);
    self.query = pqs ? __url_query_object(query) : query;
  } else if (pqs) {
    self.search = null;
    self.query = Object.create(null);
  }
  const firstIdx = questionIdx !== -1 ? questionIdx : hashIdx;
  if (firstIdx === -1) {
    if (rest.length > 0) self.pathname = rest;
  } else if (firstIdx > 0) {
    self.pathname = rest.slice(0, firstIdx);
  }
  if (__url_is_slashed(proto) && self.hostname && !self.pathname) self.pathname = "/";
  if (self.pathname || self.search) self.path = (self.pathname || "") + (self.search || "");
}

// `querystring.stringify` with its defaults
function __url_query_text(obj: any): string {
  const prim = (v: any): string => {
    if (typeof v === "string") return v;
    if (typeof v === "number") return isFinite(v) ? "" + v : "";
    if (typeof v === "bigint") return "" + v;
    if (typeof v === "boolean") return v ? "true" : "false";
    return "";
  };
  const parts: string[] = [];
  for (const k of Object.keys(obj)) {
    const v = obj[k];
    const ks = encodeURIComponent(k) + "=";
    if (Array.isArray(v)) {
      for (const x of v) parts.push(ks + encodeURIComponent(prim(x)));
    } else {
      parts.push(ks + encodeURIComponent(prim(v)));
    }
  }
  return parts.join("&");
}

// Node's `Url.prototype.format`, on any object
function __url_format_object(o: any): string {
  let auth: string = o.auth || "";
  if (auth) auth = encodeURIComponent(auth).replaceAll("%3A", ":") + "@";
  let protocol: string = o.protocol || "";
  if (protocol && !protocol.endsWith(":")) protocol += ":";
  let pathname: string = o.pathname || "";
  let hash: string = o.hash || "";
  let host = "";
  if (o.host) {
    host = auth + o.host;
  } else if (o.hostname) {
    const hostname: string = o.hostname;
    host = auth + (hostname.includes(":") && !__url_is_ipv6(hostname) ? "[" + hostname + "]" : hostname);
    if (o.port) host += ":" + o.port;
  }
  let query = "";
  if (o.query !== null && typeof o.query === "object") query = __url_query_text(o.query);
  let search: string = o.search || (query && "?" + query) || "";
  pathname = pathname.replaceAll("#", "%23").replaceAll("?", "%3F");
  if (o.slashes || __url_is_slashed(protocol)) {
    if (o.slashes || host) {
      if (pathname && pathname[0] !== "/") pathname = "/" + pathname;
      host = "//" + host;
    } else if (protocol.startsWith("file")) {
      host = "//";
    }
  }
  search = search.replaceAll("#", "%23");
  if (hash && hash[0] !== "#") hash = "#" + hash;
  if (search && search[0] !== "?") search = "?" + search;
  return protocol + host + pathname + search + hash;
}
"##;

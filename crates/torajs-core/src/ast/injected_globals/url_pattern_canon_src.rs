//! The canonicalizations and the processing of a `URLPatternInit` (URL
//! Pattern Standard), part of the TypeScript a program gets for
//! `URLPattern` ([`super::url_pattern_src`]).
//!
//! Each canonicalization runs the URL parser through the kernels the
//! `URL` class uses: a username, password, pathname, search or hash
//! through the setter of a dummy URL (with a leading `?` or `#` put in
//! front for the one the search and hash setters drop); a protocol by
//! parsing it with `://dummy.invalid/` after it. A setter swallows the
//! failure the standard throws for, so a hostname or a port is set on
//! two dummy URLs that differ in that component: a value the parser
//! refuses leaves them different. A port is set on a URL whose scheme
//! has the given protocol's default port, so that port drops out. An
//! opaque pathname is percent-encoded here with the C0 control
//! percent-encode set, up to a `?` or `#`.

pub(super) const CANON: &str = r##"
// the canonicalizations, by kind: 0 protocol, 1 username, 2 password,
// 3 hostname, 4 IPv6 hostname, 5 port, 6 pathname, 7 opaque pathname,
// 8 search, 9 hash
function __URLPattern_canon(kind: number, v: string): string {
  if (v === "") {
    return v;
  }
  const dummy = "https://dummy.invalid/";
  if (kind === 0) {
    const href = __torajs_url_parse(v + "://dummy.invalid/", "", 0);
    if (href === "") {
      throw new TypeError("Invalid URLPattern protocol: '" + v + "'");
    }
    const p = __torajs_url_part(href, 0);
    return p.substring(0, p.length - 1);
  }
  if (kind === 1) {
    return __torajs_url_part(__torajs_url_set(dummy, 1, v), 1);
  }
  if (kind === 2) {
    return __torajs_url_part(__torajs_url_set(dummy, 2, v), 2);
  }
  if (kind === 3) {
    // a value the setter refuses leaves either dummy host as it was
    const a = __torajs_url_part(__torajs_url_set("https://a.invalid/", 4, v), 4);
    if (a !== __torajs_url_part(__torajs_url_set("https://b.invalid/", 4, v), 4)) {
      throw new TypeError("Invalid URLPattern hostname: '" + v + "'");
    }
    return a;
  }
  if (kind === 4) {
    let out = "";
    for (let i = 0; i < v.length; i++) {
      const c = v.charAt(i);
      if ("0123456789abcdefABCDEF[]:".indexOf(c) < 0) {
        throw new TypeError("Invalid URLPattern IPv6 hostname: '" + v + "'");
      }
      out += c.toLowerCase();
    }
    return out;
  }
  if (kind === 5) {
    return __URLPattern_port(v, "");
  }
  if (kind === 6) {
    const lead = v.charAt(0) === "/";
    const p = __torajs_url_part(__torajs_url_set(dummy, 6, lead ? v : "/-" + v), 6);
    return lead ? p : p.substring(2);
  }
  if (kind === 7) {
    let out = "";
    for (const c of __URLPattern_cps(v)) {
      const u = c.charCodeAt(0);
      if (c === "?" || c === "#") {
        break;
      }
      if (u === 9 || u === 10 || u === 13) {
        continue;
      }
      out += u < 0x20 || u > 0x7e ? encodeURIComponent(c) : c;
    }
    return out;
  }
  // a single leading "?" or "#" is what the setter drops
  if (kind === 8) {
    return __torajs_url_part(__torajs_url_set(dummy, 7, "?" + v), 7).substring(1);
  }
  return __torajs_url_part(__torajs_url_set(dummy, 8, "#" + v), 8).substring(1);
}
// a port, its default one for the scheme `scheme` dropped
function __URLPattern_port(v: string, scheme: string): string {
  if (v === "") {
    return v;
  }
  const s = __URLPattern_defaultPort(scheme) !== "" ? scheme : "x-dummy";
  const a = __torajs_url_part(__torajs_url_set(s + "://dummy.invalid:1/", 5, v), 5);
  if (a !== __torajs_url_part(__torajs_url_set(s + "://dummy.invalid:2/", 5, v), 5)) {
    throw new TypeError("Invalid URLPattern port: '" + v + "'");
  }
  return a;
}
function __URLPattern_defaultPort(scheme: string): string {
  if (scheme === "http" || scheme === "ws") {
    return "80";
  }
  if (scheme === "https" || scheme === "wss") {
    return "443";
  }
  return scheme === "ftp" ? "21" : "";
}
function __URLPattern_special(scheme: string): boolean {
  return scheme === "file" || __URLPattern_defaultPort(scheme) !== "";
}
// the members of a URLPatternInit; undefined is a member it lacks
class __URLPattern_Init {
  protocol: string | undefined = undefined;
  username: string | undefined = undefined;
  password: string | undefined = undefined;
  hostname: string | undefined = undefined;
  port: string | undefined = undefined;
  pathname: string | undefined = undefined;
  search: string | undefined = undefined;
  hash: string | undefined = undefined;
  baseURL: string | undefined = undefined;
}
function __URLPattern_usv(v: any): string | undefined {
  return v === undefined ? undefined : `${v}`.toWellFormed();
}
// a URLPatternInit dictionary, its members read in WebIDL's order
function __URLPattern_initOf(o: any): __URLPattern_Init {
  const r = new __URLPattern_Init();
  if (o === undefined || o === null) {
    return r;
  }
  r.baseURL = __URLPattern_usv(o.baseURL);
  r.hash = __URLPattern_usv(o.hash);
  r.hostname = __URLPattern_usv(o.hostname);
  r.password = __URLPattern_usv(o.password);
  r.pathname = __URLPattern_usv(o.pathname);
  r.port = __URLPattern_usv(o.port);
  r.protocol = __URLPattern_usv(o.protocol);
  r.search = __URLPattern_usv(o.search);
  r.username = __URLPattern_usv(o.username);
  return r;
}
// the init as the dictionary a result hands back
function __URLPattern_initValue(i: __URLPattern_Init): any {
  const o: { [k: string]: string | undefined } = {};
  const keys = ["baseURL", "hash", "hostname", "password", "pathname", "port", "protocol", "search", "username"];
  const values = [i.baseURL, i.hash, i.hostname, i.password, i.pathname, i.port, i.protocol, i.search, i.username];
  for (let k = 0; k < keys.length; k++) {
    if (values[k] !== undefined) {
      o[keys[k]] = values[k];
    }
  }
  return o;
}
function __URLPattern_base(s: string, pattern: boolean): string {
  return pattern ? __URLPattern_escapePattern(s) : s;
}
function __URLPattern_absolute(s: string, pattern: boolean): boolean {
  const c = s.charAt(0);
  if (c === "/") {
    return true;
  }
  return pattern && s.length >= 2 && (c === "\\" || c === "{") && s.charAt(1) === "/";
}
function __URLPattern_strip(s: string, lead: string): string {
  return s.charAt(0) === lead ? s.substring(1) : s;
}
// process a URLPatternInit; `pattern` says its type is "pattern", and
// a "url" one starts from empty components
function __URLPattern_process(init: __URLPattern_Init, pattern: boolean): __URLPattern_Init {
  const r = new __URLPattern_Init();
  if (!pattern) {
    r.protocol = "";
    r.username = "";
    r.password = "";
    r.hostname = "";
    r.port = "";
    r.pathname = "";
    r.search = "";
    r.hash = "";
  }
  let base = "";
  const i = init;
  if (i.baseURL !== undefined) {
    base = __torajs_url_parse(i.baseURL, "", 0);
    if (base === "") {
      throw new TypeError("Invalid URLPattern base URL: '" + i.baseURL + "'");
    }
    const p = i.protocol !== undefined;
    const h = p || i.hostname !== undefined;
    const po = h || i.port !== undefined;
    const pa = po || i.pathname !== undefined;
    const s = pa || i.search !== undefined;
    if (!p) {
      const scheme = __torajs_url_part(base, 0);
      r.protocol = __URLPattern_base(scheme.substring(0, scheme.length - 1), pattern);
    }
    if (!pattern && !po && i.username === undefined) {
      r.username = __URLPattern_base(__torajs_url_part(base, 1), pattern);
      if (i.password === undefined) {
        r.password = __URLPattern_base(__torajs_url_part(base, 2), pattern);
      }
    }
    if (!h) {
      r.hostname = __URLPattern_base(__torajs_url_part(base, 4), pattern);
    }
    if (!po) {
      r.port = __URLPattern_base(__torajs_url_part(base, 5), pattern);
    }
    if (!pa) {
      r.pathname = __URLPattern_base(__torajs_url_part(base, 6), pattern);
    }
    if (!s) {
      r.search = __URLPattern_base(__torajs_url_part(base, 7).substring(1), pattern);
    }
    if (!s && i.hash === undefined) {
      r.hash = __URLPattern_base(__torajs_url_part(base, 8).substring(1), pattern);
    }
  }
  if (i.protocol !== undefined) {
    const v = i.protocol.endsWith(":") ? i.protocol.substring(0, i.protocol.length - 1) : i.protocol;
    r.protocol = pattern ? v : __URLPattern_canon(0, v);
  }
  if (i.username !== undefined) {
    r.username = pattern ? i.username : __URLPattern_canon(1, i.username);
  }
  if (i.password !== undefined) {
    r.password = pattern ? i.password : __URLPattern_canon(2, i.password);
  }
  if (i.hostname !== undefined) {
    r.hostname = pattern ? i.hostname : __URLPattern_canon(3, i.hostname);
  }
  if (i.port !== undefined) {
    const proto: string = r.protocol !== undefined ? r.protocol : "";
    r.port = pattern ? i.port : __URLPattern_port(i.port, proto);
  }
  if (i.pathname !== undefined) {
    let path: string = i.pathname;
    if (base !== "" && !__URLPattern_opaque(base) && !__URLPattern_absolute(path, pattern)) {
      const bp = __URLPattern_base(__torajs_url_part(base, 6), pattern);
      const slash = bp.lastIndexOf("/");
      if (slash >= 0) {
        path = bp.substring(0, slash + 1) + path;
      }
    }
    if (!pattern) {
      const proto: string = r.protocol !== undefined ? r.protocol : "";
      path = __URLPattern_canon(proto === "" || __URLPattern_special(proto) ? 6 : 7, path);
    }
    r.pathname = path;
  }
  if (i.search !== undefined) {
    const v = __URLPattern_strip(i.search, "?");
    r.search = pattern ? v : __URLPattern_canon(8, v);
  }
  if (i.hash !== undefined) {
    const v = __URLPattern_strip(i.hash, "#");
    r.hash = pattern ? v : __URLPattern_canon(9, v);
  }
  return r;
}
// the URL has an opaque path: no "/" after its scheme
function __URLPattern_opaque(href: string): boolean {
  return href.charAt(__torajs_url_part(href, 0).length) !== "/";
}
"##;

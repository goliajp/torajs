//! The `URLPattern` class itself, its compiled components and its
//! match, part of the TypeScript a program gets for `URLPattern`
//! ([`super::url_pattern_src`]). `$UPAT` is the name the class is
//! declared as.

pub(super) const CLASS: &str = r##"
class __URLPattern_Component {
  pattern: string;
  re: RegExp;
  names: string[];
  groups: boolean;
  constructor(pattern: string, re: RegExp, names: string[], groups: boolean) {
    this.pattern = pattern;
    this.re = re;
    this.names = names;
    this.groups = groups;
  }
}
function __URLPattern_regexp(src: string, flags: string): RegExp {
  try {
    return new RegExp(src, flags);
  } catch (e) {
    throw new TypeError("Invalid URLPattern: invalid regular expression /" + src + "/" + flags);
  }
}
function __URLPattern_compile(input: string, kind: number, o: __URLPattern_Options): __URLPattern_Component {
  const parts = __URLPattern_parse(input, o, kind);
  const names: string[] = [];
  const src = __URLPattern_regexpOf(parts, o, names);
  const re = __URLPattern_regexp(src, o.ignoreCase ? "vi" : "v");
  let groups = false;
  for (const p of parts) {
    groups = groups || p.type === "regexp";
  }
  return new __URLPattern_Component(__URLPattern_patternOf(parts, o), re, names, groups);
}
// a "url" init processed, null for one that throws
function __URLPattern_processUrl(init: __URLPattern_Init): __URLPattern_Init | null {
  try {
    return __URLPattern_process(init, false);
  } catch (e) {
    return null;
  }
}
function __URLPattern_matchesSpecial(c: __URLPattern_Component): boolean {
  for (const s of ["ftp", "file", "http", "https", "ws", "wss"]) {
    if (c.re.exec(s) !== null) {
      return true;
    }
  }
  return false;
}
function __URLPattern_ipv6(s: string): boolean {
  const c = s.charAt(0);
  return s.length >= 2 && (c === "[" || ((c === "{" || c === "\\") && s.charAt(1) === "["));
}
// the component result of matching input, null for no match
function __URLPattern_result(c: __URLPattern_Component, input: string): any {
  const m: any = c.re.exec(input);
  if (m === null) {
    return null;
  }
  const groups: { [k: string]: string | undefined } = {};
  for (let i = 1; i <= c.names.length; i++) {
    groups[c.names[i - 1]] = m[i];
  }
  return { groups: groups, input: input };
}
// the init of a constructor's pattern string, or of its URLPatternInit
function __URLPattern_patternInit(text: string, given: __URLPattern_Init | null, baseURL: string | undefined): __URLPattern_Init {
  if (given !== null) {
    if (baseURL !== undefined) {
      throw new TypeError("Invalid URLPattern: a base URL with a URLPatternInit");
    }
    return given;
  }
  const init = __URLPattern_parseCtor(text);
  if (baseURL === undefined && init.protocol === undefined) {
    throw new TypeError("Invalid URLPattern: a relative pattern needs a base URL");
  }
  init.baseURL = baseURL;
  return init;
}
// the eight component patterns of an init, its unset ones "*"
function __URLPattern_component(v: string | undefined): string {
  return v === undefined ? "*" : v;
}
class $UPAT {
  #protocol: __URLPattern_Component;
  #username: __URLPattern_Component;
  #password: __URLPattern_Component;
  #hostname: __URLPattern_Component;
  #port: __URLPattern_Component;
  #pathname: __URLPattern_Component;
  #search: __URLPattern_Component;
  #hash: __URLPattern_Component;
  constructor(input: any = undefined, base: any = undefined, options: any = undefined) {
    const str = input !== undefined && input !== null && typeof input !== "object" && typeof input !== "function";
    const text = str ? `${input}`.toWellFormed() : "";
    const given = str ? null : __URLPattern_initOf(input);
    let baseURL: string | undefined = undefined;
    let opts: any = options;
    if (options !== undefined || (base !== undefined && base !== null && typeof base !== "object" && typeof base !== "function")) {
      baseURL = `${base}`.toWellFormed();
    } else {
      opts = base;
    }
    let ignoreCase = false;
    if (opts !== undefined && opts !== null) {
      if (typeof opts !== "object" && typeof opts !== "function") {
        throw new TypeError("URLPattern options must be an object");
      }
      ignoreCase = !!opts.ignoreCase;
    }
    const init = __URLPattern_patternInit(text, given, baseURL);
    const p = __URLPattern_process(init, true);
    const protocol = __URLPattern_component(p.protocol);
    let port = __URLPattern_component(p.port);
    if (__URLPattern_special(protocol) && port === __URLPattern_defaultPort(protocol)) {
      port = "";
    }
    const plain = new __URLPattern_Options("", "", false);
    this.#protocol = __URLPattern_compile(protocol, 0, plain);
    this.#username = __URLPattern_compile(__URLPattern_component(p.username), 1, plain);
    this.#password = __URLPattern_compile(__URLPattern_component(p.password), 2, plain);
    const host = __URLPattern_component(p.hostname);
    const hostOptions = new __URLPattern_Options(".", "", false);
    this.#hostname = __URLPattern_compile(host, __URLPattern_ipv6(host) ? 4 : 3, hostOptions);
    this.#port = __URLPattern_compile(port, 5, plain);
    const other = new __URLPattern_Options("", "", ignoreCase);
    const path = __URLPattern_component(p.pathname);
    if (__URLPattern_matchesSpecial(this.#protocol)) {
      this.#pathname = __URLPattern_compile(path, 6, new __URLPattern_Options("/", "/", ignoreCase));
    } else {
      this.#pathname = __URLPattern_compile(path, 7, other);
    }
    this.#search = __URLPattern_compile(__URLPattern_component(p.search), 8, other);
    this.#hash = __URLPattern_compile(__URLPattern_component(p.hash), 9, other);
  }
  get protocol(): string {
    return this.#protocol.pattern;
  }
  get username(): string {
    return this.#username.pattern;
  }
  get password(): string {
    return this.#password.pattern;
  }
  get hostname(): string {
    return this.#hostname.pattern;
  }
  get port(): string {
    return this.#port.pattern;
  }
  get pathname(): string {
    return this.#pathname.pattern;
  }
  get search(): string {
    return this.#search.pattern;
  }
  get hash(): string {
    return this.#hash.pattern;
  }
  get hasRegExpGroups(): boolean {
    return this.#protocol.groups || this.#username.groups || this.#password.groups
      || this.#hostname.groups || this.#port.groups || this.#pathname.groups
      || this.#search.groups || this.#hash.groups;
  }
  static {
    Object.defineProperty($UPAT.prototype, Symbol.toStringTag, { value: "URLPattern", configurable: true });
  }
  test(input: any = undefined, base: any = undefined): boolean {
    return this.#match(input, base) !== null;
  }
  exec(input: any = undefined, base: any = undefined): any {
    return this.#match(input, base);
  }
  #match(input: any, base: any): any {
    const inputs: any[] = [];
    let c: string[] = [];
    if (input === undefined || input === null || typeof input === "object" || typeof input === "function") {
      if (base !== undefined) {
        throw new TypeError("URLPattern: a base URL with a URLPatternInit");
      }
      const init = __URLPattern_initOf(input);
      inputs.push(__URLPattern_initValue(init));
      const r = __URLPattern_processUrl(init);
      if (r === null) {
        return null;
      }
      c = [r.protocol as string, r.username as string, r.password as string, r.hostname as string,
        r.port as string, r.pathname as string, r.search as string, r.hash as string];
    } else {
      const s = `${input}`.toWellFormed();
      inputs.push(s);
      let href = "";
      if (base !== undefined) {
        const b = `${base}`.toWellFormed();
        inputs.push(b);
        if (__torajs_url_parse(b, "", 0) === "") {
          return null;
        }
        href = __torajs_url_parse(s, b, 1);
      } else {
        href = __torajs_url_parse(s, "", 0);
      }
      if (href === "") {
        return null;
      }
      const scheme = __torajs_url_part(href, 0);
      c = [scheme.substring(0, scheme.length - 1), __torajs_url_part(href, 1), __torajs_url_part(href, 2),
        __torajs_url_part(href, 4), __torajs_url_part(href, 5), __torajs_url_part(href, 6),
        __torajs_url_part(href, 7).substring(1), __torajs_url_part(href, 8).substring(1)];
    }
    const comps = [this.#protocol, this.#username, this.#password, this.#hostname,
      this.#port, this.#pathname, this.#search, this.#hash];
    const res: any[] = [];
    for (let i = 0; i < 8; i++) {
      const r = __URLPattern_result(comps[i], c[i]);
      if (r === null) {
        return null;
      }
      res.push(r);
    }
    return {
      hash: res[7],
      hostname: res[3],
      inputs: inputs,
      password: res[2],
      pathname: res[5],
      port: res[4],
      protocol: res[0],
      search: res[6],
      username: res[1],
    };
  }
}
"##;

//! Parsing a pattern string into a part list, and the regular
//! expression and the pattern string a part list generates (URL Pattern
//! Standard), part of the TypeScript a program gets for `URLPattern`
//! ([`super::url_pattern_src`]). The standard's encoding callback is
//! the canonicalization kind the parser holds
//! ([`super::url_pattern_canon_src`]).

pub(super) const PARSE: &str = r##"
// a part's type is "fixed-text", "regexp", "segment-wildcard" or
// "full-wildcard"; its modifier is "", "?", "*" or "+"
class __URLPattern_Part {
  type: string;
  value: string;
  modifier: string;
  name: string;
  prefix: string;
  suffix: string;
  constructor(type: string, value: string, modifier: string, name: string, prefix: string, suffix: string) {
    this.type = type;
    this.value = value;
    this.modifier = modifier;
    this.name = name;
    this.prefix = prefix;
    this.suffix = suffix;
  }
}
class __URLPattern_Options {
  delimiter: string;
  prefix: string;
  ignoreCase: boolean;
  constructor(delimiter: string, prefix: string, ignoreCase: boolean) {
    this.delimiter = delimiter;
    this.prefix = prefix;
    this.ignoreCase = ignoreCase;
  }
}
class __URLPattern_Parser {
  tokens: __URLPattern_Token[];
  kind: number;
  segment: string;
  parts: __URLPattern_Part[] = [];
  pending: string = "";
  index: number = 0;
  numeric: number = 0;
  constructor(tokens: __URLPattern_Token[], kind: number, segment: string) {
    this.tokens = tokens;
    this.kind = kind;
    this.segment = segment;
  }
  take(type: string): __URLPattern_Token | null {
    const t = this.tokens[this.index];
    if (t.type !== type) {
      return null;
    }
    this.index++;
    return t;
  }
  modifier(): string {
    let t = this.take("other-modifier");
    if (t === null) {
      t = this.take("asterisk");
    }
    return t === null ? "" : t.value;
  }
  regexpOrWildcard(name: __URLPattern_Token | null): __URLPattern_Token | null {
    const t = this.take("regexp");
    if (name === null && t === null) {
      return this.take("asterisk");
    }
    return t;
  }
  text(): string {
    let s = "";
    while (true) {
      let t = this.take("char");
      if (t === null) {
        t = this.take("escaped-char");
      }
      if (t === null) {
        return s;
      }
      s += t.value;
    }
  }
  flush(): void {
    if (this.pending === "") {
      return;
    }
    const v = __URLPattern_canon(this.kind, this.pending);
    this.pending = "";
    this.parts.push(new __URLPattern_Part("fixed-text", v, "", "", "", ""));
  }
  add(prefix: string, name: __URLPattern_Token | null, re: __URLPattern_Token | null, suffix: string, modifier: string): void {
    if (name === null && re === null && modifier === "") {
      this.pending += prefix;
      return;
    }
    this.flush();
    if (name === null && re === null) {
      if (prefix !== "") {
        const v = __URLPattern_canon(this.kind, prefix);
        this.parts.push(new __URLPattern_Part("fixed-text", v, modifier, "", "", ""));
      }
      return;
    }
    let value = "";
    if (re === null) {
      value = this.segment;
    } else if (re.type === "asterisk") {
      value = ".*";
    } else {
      value = re.value;
    }
    let type = "regexp";
    if (value === this.segment) {
      type = "segment-wildcard";
      value = "";
    } else if (value === ".*") {
      type = "full-wildcard";
      value = "";
    }
    let id = "";
    if (name !== null) {
      id = name.value;
    } else {
      id = `${this.numeric}`;
      this.numeric++;
    }
    for (const p of this.parts) {
      if (p.name === id) {
        throw new TypeError("Invalid URLPattern: duplicate group name '" + id + "'");
      }
    }
    const pre = __URLPattern_canon(this.kind, prefix);
    const suf = __URLPattern_canon(this.kind, suffix);
    this.parts.push(new __URLPattern_Part(type, value, modifier, id, pre, suf));
  }
}
function __URLPattern_escapeRegexp(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charAt(i);
    if (".+*?^${}()[]|/\\".indexOf(c) >= 0) {
      out += "\\";
    }
    out += c;
  }
  return out;
}
function __URLPattern_escapePattern(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charAt(i);
    if ("+*?:{}()\\".indexOf(c) >= 0) {
      out += "\\";
    }
    out += c;
  }
  return out;
}
function __URLPattern_segment(o: __URLPattern_Options): string {
  return "[^" + __URLPattern_escapeRegexp(o.delimiter) + "]+?";
}
function __URLPattern_parse(input: string, o: __URLPattern_Options, kind: number): __URLPattern_Part[] {
  const p = new __URLPattern_Parser(__URLPattern_tokenize(input, true), kind, __URLPattern_segment(o));
  while (p.index < p.tokens.length) {
    const ch = p.take("char");
    let name = p.take("name");
    let re = p.regexpOrWildcard(name);
    if (name !== null || re !== null) {
      let prefix = ch !== null ? ch.value : "";
      if (prefix !== "" && prefix !== o.prefix) {
        p.pending += prefix;
        prefix = "";
      }
      p.flush();
      p.add(prefix, name, re, "", p.modifier());
      continue;
    }
    const fixed = ch !== null ? ch : p.take("escaped-char");
    if (fixed !== null) {
      p.pending += fixed.value;
      continue;
    }
    if (p.take("open") !== null) {
      const prefix = p.text();
      name = p.take("name");
      re = p.regexpOrWildcard(name);
      const suffix = p.text();
      if (p.take("close") === null) {
        throw new TypeError("Invalid URLPattern: expected '}'");
      }
      p.add(prefix, name, re, suffix, p.modifier());
      continue;
    }
    p.flush();
    if (p.take("end") === null) {
      throw new TypeError("Invalid URLPattern: unexpected '" + p.tokens[p.index].value + "'");
    }
  }
  return p.parts;
}
// the regular expression of a part list; the group names go to names
function __URLPattern_regexpOf(parts: __URLPattern_Part[], o: __URLPattern_Options, names: string[]): string {
  let r = "^";
  for (const part of parts) {
    if (part.type === "fixed-text") {
      if (part.modifier === "") {
        r += __URLPattern_escapeRegexp(part.value);
      } else {
        r += "(?:" + __URLPattern_escapeRegexp(part.value) + ")" + part.modifier;
      }
      continue;
    }
    names.push(part.name);
    let value = part.value;
    if (part.type === "segment-wildcard") {
      value = __URLPattern_segment(o);
    } else if (part.type === "full-wildcard") {
      value = ".*";
    }
    const pre = __URLPattern_escapeRegexp(part.prefix);
    const suf = __URLPattern_escapeRegexp(part.suffix);
    const once = part.modifier === "" || part.modifier === "?";
    if (pre === "" && suf === "") {
      r += once ? "(" + value + ")" + part.modifier : "((?:" + value + ")" + part.modifier + ")";
    } else if (once) {
      r += "(?:" + pre + "(" + value + ")" + suf + ")" + part.modifier;
    } else {
      r += "(?:" + pre + "((?:" + value + ")(?:" + suf + pre + "(?:" + value + "))*)" + suf + ")";
      if (part.modifier === "*") {
        r += "?";
      }
    }
  }
  return r + "$";
}
function __URLPattern_digit(s: string): boolean {
  const c = s.charCodeAt(0);
  return c >= 48 && c <= 57;
}
function __URLPattern_patternOf(parts: __URLPattern_Part[], o: __URLPattern_Options): string {
  let r = "";
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i];
    const prev: __URLPattern_Part | null = i > 0 ? parts[i - 1] : null;
    const next: __URLPattern_Part | null = i < parts.length - 1 ? parts[i + 1] : null;
    if (part.type === "fixed-text") {
      const v = __URLPattern_escapePattern(part.value);
      r += part.modifier === "" ? v : "{" + v + "}" + part.modifier;
      continue;
    }
    const custom = !__URLPattern_digit(part.name);
    let group = part.suffix !== "" || (part.prefix !== "" && part.prefix !== o.prefix);
    if (!group && custom && part.type === "segment-wildcard" && part.modifier === "" && next !== null
      && next.prefix === "" && next.suffix === "") {
      if (next.type === "fixed-text") {
        group = next.value !== "" && __URLPattern_nameCp(__URLPattern_cps(next.value)[0], false);
      } else {
        group = __URLPattern_digit(next.name);
      }
    }
    if (!group && part.prefix === "" && prev !== null && prev.type === "fixed-text"
      && prev.value !== "" && prev.value.substring(prev.value.length - 1) === o.prefix) {
      group = true;
    }
    if (group) {
      r += "{";
    }
    r += __URLPattern_escapePattern(part.prefix);
    if (custom) {
      r += ":" + part.name;
    }
    if (part.type === "regexp") {
      r += "(" + part.value + ")";
    } else if (part.type === "segment-wildcard" && !custom) {
      r += "(" + __URLPattern_segment(o) + ")";
    } else if (part.type === "full-wildcard") {
      if (!custom && (prev === null || prev.type === "fixed-text" || prev.modifier !== "" || group || part.prefix !== "")) {
        r += "*";
      } else {
        r += "(.*)";
      }
    }
    if (part.type === "segment-wildcard" && custom && part.suffix !== ""
      && __URLPattern_nameCp(__URLPattern_cps(part.suffix)[0], false)) {
      r += "\\";
    }
    r += __URLPattern_escapePattern(part.suffix);
    if (group) {
      r += "}";
    }
    r += part.modifier;
  }
  return r;
}
"##;

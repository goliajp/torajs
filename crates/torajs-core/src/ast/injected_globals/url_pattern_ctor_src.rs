//! The constructor string parser of the URL Pattern Standard ("parse a
//! constructor string"), part of the TypeScript a program gets for
//! `URLPattern` ([`super::url_pattern_src`]): it splits a pattern string
//! such as `https://*.example.com/:id` into the members of a
//! `URLPatternInit`, with a lenient tokenizer.

pub(super) const CTOR: &str = r##"
// the constructor string parser: a pattern string split into the
// members of a URLPatternInit
class __URLPattern_CtorParser {
  input: string[];
  tokens: __URLPattern_Token[];
  result: __URLPattern_Init = new __URLPattern_Init();
  start: number = 0;
  index: number = 0;
  step: number = 1;
  depth: number = 0;
  brackets: number = 0;
  special: boolean = false;
  state: string = "init";
  constructor(input: string) {
    this.input = __URLPattern_cps(input);
    this.tokens = __URLPattern_tokenize(input, false);
  }
  at(i: number): __URLPattern_Token {
    return i < this.tokens.length ? this.tokens[i] : this.tokens[this.tokens.length - 1];
  }
  is(off: number, v: string): boolean {
    const t = this.at(this.index + off);
    return t.value === v && (t.type === "char" || t.type === "escaped-char" || t.type === "invalid-char");
  }
  searchPrefix(): boolean {
    if (this.is(0, "?")) {
      return true;
    }
    if (this.tokens[this.index].value !== "?") {
      return false;
    }
    if (this.index === 0) {
      return true;
    }
    const t = this.at(this.index - 1).type;
    return t !== "name" && t !== "regexp" && t !== "close" && t !== "asterisk";
  }
  piece(): string {
    const from = this.at(this.start).index;
    return this.input.slice(from, this.tokens[this.index].index).join("");
  }
  rewind(state: string): void {
    this.index = this.start;
    this.step = 0;
    this.state = state;
  }
  set(name: string, v: string): void {
    const r = this.result;
    if (name === "protocol") {
      r.protocol = v;
    } else if (name === "username") {
      r.username = v;
    } else if (name === "password") {
      r.password = v;
    } else if (name === "hostname") {
      r.hostname = v;
    } else if (name === "port") {
      r.port = v;
    } else if (name === "pathname") {
      r.pathname = v;
    } else if (name === "search") {
      r.search = v;
    } else if (name === "hash") {
      r.hash = v;
    }
  }
  change(to: string, skip: number): void {
    const s = this.state;
    const r = this.result;
    if (s !== "init" && s !== "authority" && s !== "done") {
      this.set(s, this.piece());
    }
    if (s !== "init" && to !== "done") {
      const early = s === "protocol" || s === "authority" || s === "username" || s === "password";
      if (early && (to === "port" || to === "pathname" || to === "search" || to === "hash")
        && r.hostname === undefined) {
        r.hostname = "";
      }
      const host = early || s === "hostname" || s === "port";
      if (host && (to === "search" || to === "hash") && r.pathname === undefined) {
        r.pathname = this.special ? "/" : "";
      }
      if ((host || s === "pathname") && to === "hash" && r.search === undefined) {
        r.search = "";
      }
    }
    this.state = to;
    this.index += skip;
    this.start = this.index;
    this.step = 0;
  }
}
function __URLPattern_ctorStep(p: __URLPattern_CtorParser): void {
  const s = p.state;
  if (s === "init") {
    if (p.is(0, ":")) {
      p.rewind("protocol");
    }
  } else if (s === "protocol") {
    if (p.is(0, ":")) {
      const c = __URLPattern_compile(p.piece(), 0, new __URLPattern_Options("", "", false));
      p.special = __URLPattern_matchesSpecial(c);
      if (p.is(1, "/") && p.is(2, "/")) {
        p.change("authority", 3);
      } else {
        p.change(p.special ? "authority" : "pathname", 1);
      }
    }
  } else if (s === "authority") {
    if (p.is(0, "@")) {
      p.rewind("username");
    } else if (p.is(0, "/") || p.searchPrefix() || p.is(0, "#")) {
      p.rewind("hostname");
    }
  } else if (s === "username") {
    if (p.is(0, ":")) {
      p.change("password", 1);
    } else if (p.is(0, "@")) {
      p.change("hostname", 1);
    }
  } else if (s === "password") {
    if (p.is(0, "@")) {
      p.change("hostname", 1);
    }
  } else if (s === "hostname") {
    if (p.is(0, "[")) {
      p.brackets++;
    } else if (p.is(0, "]")) {
      p.brackets--;
    } else if (p.is(0, ":") && p.brackets === 0) {
      p.change("port", 1);
    } else if (p.is(0, "/")) {
      p.change("pathname", 0);
    } else if (p.searchPrefix()) {
      p.change("search", 1);
    } else if (p.is(0, "#")) {
      p.change("hash", 1);
    }
  } else if (s === "port") {
    if (p.is(0, "/")) {
      p.change("pathname", 0);
    } else if (p.searchPrefix()) {
      p.change("search", 1);
    } else if (p.is(0, "#")) {
      p.change("hash", 1);
    }
  } else if (s === "pathname") {
    if (p.searchPrefix()) {
      p.change("search", 1);
    } else if (p.is(0, "#")) {
      p.change("hash", 1);
    }
  } else if (s === "search") {
    if (p.is(0, "#")) {
      p.change("hash", 1);
    }
  }
}
function __URLPattern_parseCtor(input: string): __URLPattern_Init {
  const p = new __URLPattern_CtorParser(input);
  while (p.index < p.tokens.length) {
    p.step = 1;
    const t = p.tokens[p.index].type;
    if (t === "end") {
      if (p.state === "init") {
        p.rewind("init");
        if (p.is(0, "#")) {
          p.change("hash", 1);
        } else if (p.searchPrefix()) {
          p.change("search", 1);
        } else {
          p.change("pathname", 0);
        }
        p.index += p.step;
        continue;
      }
      if (p.state === "authority") {
        p.rewind("hostname");
        p.index += p.step;
        continue;
      }
      p.change("done", 0);
      break;
    }
    if (t === "open") {
      p.depth++;
      p.index += p.step;
      continue;
    }
    if (p.depth > 0) {
      if (t === "close") {
        p.depth--;
      } else {
        p.index += p.step;
        continue;
      }
    }
    __URLPattern_ctorStep(p);
    p.index += p.step;
  }
  if (p.result.hostname !== undefined && p.result.port === undefined) {
    p.result.port = "";
  }
  return p.result;
}
"##;

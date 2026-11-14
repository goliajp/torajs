//! The tokenizer of the URL Pattern Standard ("tokenizing"), part of
//! the TypeScript a program gets for `URLPattern`
//! ([`super::url_pattern_src`]). A pattern string is read as a list of
//! code points, each held as its own string; a token's index is its
//! position in that list. A strict tokenizer throws the `TypeError` of
//! an invalid character, a lenient one (the constructor string parser's)
//! answers an `invalid-char` token for it.

pub(super) const TOKENS: &str = r##"
class __URLPattern_Token {
  type: string;
  index: number;
  value: string;
  constructor(type: string, index: number, value: string) {
    this.type = type;
    this.index = index;
    this.value = value;
  }
}
class __URLPattern_Tokenizer {
  input: string[];
  strict: boolean;
  tokens: __URLPattern_Token[] = [];
  index: number = 0;
  next: number = 0;
  constructor(input: string[], strict: boolean) {
    this.input = input;
    this.strict = strict;
  }
  take(): string {
    const c = this.input[this.next];
    this.next++;
    return c;
  }
  add(type: string, next: number, at: number, len: number): void {
    const value = this.input.slice(at, at + len).join("");
    this.tokens.push(new __URLPattern_Token(type, this.index, value));
    this.index = next;
  }
  addTo(type: string, next: number, at: number): void {
    this.add(type, next, at, next - at);
  }
  addOne(type: string): void {
    this.addTo(type, this.next, this.index);
  }
  error(next: number, at: number): void {
    if (this.strict) {
      throw new TypeError("Invalid URLPattern: invalid pattern character at " + at);
    }
    this.addTo("invalid-char", next, at);
  }
}
// the code points of a string, each as its own string
function __URLPattern_cps(s: string): string[] {
  const out: string[] = [];
  let i = 0;
  while (i < s.length) {
    const c = s.charCodeAt(i);
    const n = c >= 0xd800 && c <= 0xdbff && i + 1 < s.length ? 2 : 1;
    out.push(s.substring(i, i + n));
    i += n;
  }
  return out;
}
function __URLPattern_ascii(c: string): boolean {
  return c.length === 1 && c.charCodeAt(0) < 0x80;
}
function __URLPattern_nameCp(c: string, first: boolean): boolean {
  if (first) {
    return /^[$_\p{ID_Start}]$/u.test(c);
  }
  return /^[$‌‍\p{ID_Continue}]$/u.test(c);
}
// a regexp group from the "(" at t.index; an error token in lenient mode
function __URLPattern_regexpToken(t: __URLPattern_Tokenizer): void {
  const n = t.input.length;
  let depth = 1;
  let pos = t.next;
  const start = pos;
  while (pos < n) {
    t.next = pos;
    let c = t.take();
    if (!__URLPattern_ascii(c) || (pos === start && c === "?")) {
      t.error(start, t.index);
      return;
    }
    if (c === "\\") {
      if (pos === n - 1) {
        t.error(start, t.index);
        return;
      }
      c = t.take();
      if (!__URLPattern_ascii(c)) {
        t.error(start, t.index);
        return;
      }
      pos = t.next;
      continue;
    }
    if (c === ")") {
      depth--;
      if (depth === 0) {
        pos = t.next;
        break;
      }
    } else if (c === "(") {
      depth++;
      if (pos === n - 1) {
        t.error(start, t.index);
        return;
      }
      const tmp = t.next;
      if (t.take() !== "?") {
        t.error(start, t.index);
        return;
      }
      t.next = tmp;
    }
    pos = t.next;
  }
  if (depth !== 0 || pos - start - 1 === 0) {
    t.error(start, t.index);
    return;
  }
  t.add("regexp", pos, start, pos - start - 1);
}
function __URLPattern_tokenize(input: string, strict: boolean): __URLPattern_Token[] {
  const t = new __URLPattern_Tokenizer(__URLPattern_cps(input), strict);
  const n = t.input.length;
  while (t.index < n) {
    t.next = t.index;
    const c = t.take();
    if (c === "*") {
      t.addOne("asterisk");
    } else if (c === "+" || c === "?") {
      t.addOne("other-modifier");
    } else if (c === "\\") {
      if (t.index === n - 1) {
        t.error(t.next, t.index);
        continue;
      }
      const escaped = t.next;
      t.take();
      t.addTo("escaped-char", t.next, escaped);
    } else if (c === "{") {
      t.addOne("open");
    } else if (c === "}") {
      t.addOne("close");
    } else if (c === ":") {
      let pos = t.next;
      const start = pos;
      while (pos < n) {
        t.next = pos;
        if (!__URLPattern_nameCp(t.take(), pos === start)) {
          break;
        }
        pos = t.next;
      }
      if (pos <= start) {
        t.error(start, t.index);
        continue;
      }
      t.addTo("name", pos, start);
    } else if (c === "(") {
      __URLPattern_regexpToken(t);
    } else {
      t.addOne("char");
    }
  }
  t.addTo("end", t.index, t.index);
  return t.tokens;
}
"##;

//! The `internal/util/fn_kind` module's source: which kind of function
//! a value is (`AsyncFunction`, `GeneratorFunction`, ...), for
//! `util.types` and for the base `util.inspect` prints ahead of a
//! function. A module of its own, so a program importing one check of
//! `util/types` does not land the whole of `inspect`.

pub(super) const SRC: &str = r#"function __ident_code(c: number): boolean {
  return (c >= 48 && c <= 57) || (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95 || c === 36 || c > 127;
}

// the index just past the parenthesis that closes the one at `open`
function __close_paren(s: string, open: number): number {
  let level = 0;
  for (let i = open; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c === 40) level++;
    else if (c === 41) {
      level--;
      if (level === 0) return i + 1;
    }
  }
  return s.length;
}

// whether a function's source text starts with the `async` keyword
// rather than a parameter or a method named `async`
function __async_source(src: string): boolean {
  if (!src.startsWith("async") || (src.length > 5 && __ident_code(src.charCodeAt(5)))) return false;
  const rest = src.slice(5).trimStart();
  if (rest.startsWith("=>") || rest.startsWith("=") || rest.length === 0) return false;
  if (rest.startsWith("(")) return src.slice(5 + (src.length - 5 - rest.length) + __close_paren(rest, 0)).trimStart().startsWith("=>");
  return true;
}

function __generator_source(src: string): boolean {
  let s = src;
  if (__async_source(s)) s = s.slice(5).trimStart();
  if (s.startsWith("*")) return true;
  if (!s.startsWith("function")) return false;
  return s.slice(8).trimStart().startsWith("*");
}

// Node's `isAsyncFunction` / `isGeneratorFunction`: the function's
// toStringTag, or the keywords its source text starts with
export function functionKind(fn: any): string {
  const tag = Object.prototype.toString.call(fn).slice(8, -1);
  if (tag === "AsyncFunction" || tag === "GeneratorFunction" || tag === "AsyncGeneratorFunction") return tag;
  const src: string = Function.prototype.toString.call(fn);
  const isAsync = __async_source(src);
  const isGen = __generator_source(src);
  if (isAsync && isGen) return "AsyncGeneratorFunction";
  if (isAsync) return "AsyncFunction";
  if (isGen) return "GeneratorFunction";
  return "Function";
}
"#;

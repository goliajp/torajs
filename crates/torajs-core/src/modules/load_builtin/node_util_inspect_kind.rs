//! The `internal/util/inspect` module's source, part three: the base
//! Node prints ahead of an object's entries for a function or class, an
//! error (its stack, renamed after its constructor where Node renames
//! it) and a boxed primitive.

pub(super) const SRC: &str = r#"// the bases Node prints ahead of an object's entries: functions and
// classes, errors and their stacks, boxed primitives

function __ident_code(c: number): boolean {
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

const __class_re = /^(\s+[^(]*?)\s*{/;
const __comments_re = /(\/\/.*?\n)|(\/\*(.|\n)*?\*\/)/g;

function __class_base(value: any, constructor: string | null, tag: string): string {
  const hasName = Object.prototype.hasOwnProperty.call(value, "name");
  const name = (hasName && value.name) || "(anonymous)";
  let base = "class " + name;
  if (constructor !== "Function" && constructor !== null) base += " [" + constructor + "]";
  if (tag !== "" && constructor !== tag) base += " [" + tag + "]";
  if (constructor !== null) {
    const superName = Object.getPrototypeOf(value).name;
    if (superName) base += " extends " + superName;
  } else {
    base += " extends [null prototype]";
  }
  return "[" + base + "]";
}

export function functionBase(value: any, constructor: string | null, tag: string): string {
  const src: string = Function.prototype.toString.call(value);
  if (src.startsWith("class") && src.endsWith("}")) {
    const slice = src.slice(5, -1);
    const brace = slice.indexOf("{");
    if (brace !== -1 && (!slice.slice(0, brace).includes("(") || __class_re.exec(slice.replace(__comments_re, "")) !== null))
      return __class_base(value, constructor, tag);
  }
  const type = functionKind(value);
  let base = "[" + type;
  if (constructor === null) base += " (null prototype)";
  if (value.name === "") base += " (anonymous)";
  else base += ": " + value.name;
  base += "]";
  // an async or generator function whose prototype is Function's
  // still names no constructor beside its kind
  if (constructor !== type && constructor !== null && constructor !== "Function") base += " " + constructor;
  if (tag !== "" && constructor !== tag) base += " [" + tag + "]";
  return base;
}

function __improve_stack(stack: string, constructor: string | null, name: string, tag: string): string {
  let len = name.length;
  if (
    constructor === null ||
    (name.endsWith("Error") && stack.startsWith(name) && (stack.length === len || stack.charAt(len) === ":" || stack.charAt(len) === "\n"))
  ) {
    let fallback = "Error";
    if (constructor === null) {
      const start = /^([A-Z][a-z_ A-Z0-9[\]()-]+)(?::|\n\s+at)/.exec(stack) || /^([a-z_A-Z0-9-]*Error)$/.exec(stack);
      fallback = (start !== null && start[1]) || "";
      len = fallback.length;
      if (fallback === "") fallback = "Error";
    }
    const prefix = getPrefix(constructor, tag, fallback, "").slice(0, -1);
    if (name !== prefix) {
      if (prefix.includes(name)) {
        if (len === 0) stack = prefix + ": " + stack;
        else stack = prefix + stack.slice(len);
      } else {
        stack = prefix + " [" + name + "]" + stack.slice(len);
      }
    }
  }
  return stack;
}

// an error as its stack, in brackets when the stack has no frames;
// its `cause` and `errors` join the keys printed after it
export function formatError(err: any, constructor: string | null, tag: string, ctx: InspectCtx, keys: any[]): string {
  const name = err.name != null ? String(err.name) : "Error";
  let stack: string = err.stack ? String(err.stack) : Error.prototype.toString.call(err);
  if (!ctx.showHidden && keys.length !== 0) {
    for (const k of ["name", "message", "stack"]) {
      const index = keys.indexOf(k);
      if (index !== -1 && stack.includes(err[k])) keys.splice(index, 1);
    }
  }
  if ("cause" in err && !keys.includes("cause")) keys.push("cause");
  if (Array.isArray(err.errors) && !keys.includes("errors")) keys.push("errors");
  stack = __improve_stack(stack, constructor, name, tag);
  let pos = (err.message && stack.indexOf(err.message)) || -1;
  if (pos !== -1) pos += err.message.length;
  if (stack.indexOf("\n    at", pos) === -1) stack = "[" + stack + "]";
  if (ctx.indentationLvl !== 0) stack = stack.split("\n").join("\n" + " ".repeat(ctx.indentationLvl));
  return stack;
}

export function boxedBase(value: any, ctx: InspectCtx, keys: any[], constructor: string | null, tag: string, kind: string): string {
  if (kind === "String") keys.splice(0, value.length);
  let base = "[" + kind;
  if (kind !== constructor) base += constructor === null ? " (null prototype)" : " (" + constructor + ")";
  base += ": " + formatPrimitive(value.valueOf(), ctx) + "]";
  if (tag !== "" && tag !== constructor) base += " [" + tag + "]";
  return base;
}
"#;

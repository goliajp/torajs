//! The `assert` module's source, part one: `AssertionError` and the
//! messages a failed check generates. Each message's first line is the
//! one Node prints (the comparison's header, or `actual == expected`);
//! what follows is both values in full rather than Node's line diff.
//! Values are named as Node's `util.inspect` names them: compact for
//! `ifError` and the regular-expression checks, expanded (one entry per
//! line, keys sorted) for the comparisons.

pub(super) const SRC: &str = r#"
export type AssertMessage = string | Error;

export interface AssertionErrorOptions {
  message?: string;
  actual?: unknown;
  expected?: unknown;
  operator?: string;
}

// how assertion messages name a value: Node's `util.inspect`, either
// compact (one line where it fits) or expanded (every entry on its own
// line, keys sorted) as the comparison messages print it
function __inspect_str(v: string): string {
  let q = "'";
  if (v.includes("'")) {
    if (!v.includes('"')) q = '"';
    else if (!v.includes("`") && !v.includes("${")) q = "`";
  }
  let out = q;
  for (const ch of v) {
    if (ch === q || ch === "\\") out += "\\" + ch;
    else if (ch === "\n") out += "\\n";
    else if (ch === "\t") out += "\\t";
    else if (ch === "\r") out += "\\r";
    else out += ch;
  }
  return out + q;
}

function __is_ident(k: string): boolean {
  if (k.length === 0) return false;
  for (let i = 0; i < k.length; i++) {
    const c = k.charCodeAt(i);
    const alpha = (c >= 65 && c <= 90) || (c >= 97 && c <= 122) || c === 95 || c === 36;
    if (!alpha && !(i > 0 && c >= 48 && c <= 57)) return false;
  }
  return true;
}

function __key_text(k: string): string {
  return __is_ident(k) ? k : __inspect_str(k);
}

function __ctor_name(v: any): string {
  const proto = Object.getPrototypeOf(v);
  if (proto === null) return "[Object: null prototype]";
  const ctor = proto.constructor;
  if (typeof ctor === "function" && typeof ctor.name === "string") return ctor.name;
  return "";
}

// the entries and the opening of a container, or null for a leaf
function __entries(v: any, expanded: boolean, depth: number, seen: any[]): string[] {
  const out: string[] = [];
  if (Array.isArray(v) || __is_typed(v)) {
    let holes = 0;
    const flush = (): void => {
      if (holes > 0) out.push("<" + holes + " empty item" + (holes > 1 ? "s" : "") + ">");
      holes = 0;
    };
    for (let i = 0; i < v.length; i++) {
      if (!(i in v)) {
        holes++;
        continue;
      }
      flush();
      out.push(__inspect_at(v[i], expanded, depth + 1, seen));
    }
    flush();
    return out;
  }
  if (v instanceof Map) {
    v.forEach((val: any, key: any) => {
      out.push(
        __inspect_at(key, expanded, depth + 1, seen) + " => " + __inspect_at(val, expanded, depth + 1, seen),
      );
    });
    return out;
  }
  if (v instanceof Set) {
    v.forEach((val: any) => {
      out.push(__inspect_at(val, expanded, depth + 1, seen));
    });
    return out;
  }
  const keys = Object.keys(v);
  if (expanded) keys.sort();
  for (const k of keys) out.push(__key_text(k) + ": " + __inspect_at(v[k], expanded, depth + 1, seen));
  for (const s of Object.getOwnPropertySymbols(v)) {
    if (Object.prototype.propertyIsEnumerable.call(v, s))
      out.push("[" + s.toString() + "]: " + __inspect_at(v[s], expanded, depth + 1, seen));
  }
  return out;
}

function __is_typed(v: any): boolean {
  return ArrayBuffer.isView(v) && !(v instanceof DataView);
}

function __hex_bytes(buf: any): string {
  const bytes = new Uint8Array(buf);
  let hex = "";
  for (let i = 0; i < bytes.length; i++) {
    if (i > 0) hex += " ";
    if (bytes[i] < 16) hex += "0";
    hex += bytes[i].toString(16);
  }
  return hex;
}

// a value Node prints by its bytes or in brackets, or null for the rest
function __inspect_special(v: any, expanded: boolean, depth: number, seen: any[]): string | null {
  const tag: string = Object.prototype.toString.call(v);
  if (tag === "[object ArrayBuffer]" || tag === "[object SharedArrayBuffer]")
    return __ctor_name(v) + " { [Uint8Contents]: <" + __hex_bytes(v) + ">, byteLength: " + v.byteLength + " }";
  if (v instanceof DataView) {
    const buf = __inspect_at(v.buffer, expanded, depth + 1, seen);
    return "DataView { byteLength: " + v.byteLength + ", byteOffset: " + v.byteOffset + ", buffer: " + buf + " }";
  }
  const kind = tag.slice(8, -1);
  if (kind === "Number" || kind === "String" || kind === "Boolean" || kind === "BigInt" || kind === "Symbol")
    return "[" + kind + ": " + __inspect_at(v.valueOf(), expanded, depth + 1, seen) + "]";
  if (v instanceof Error) {
    const fields: string[] = [];
    for (const k of ["cause", "errors"]) {
      if (Object.prototype.hasOwnProperty.call(v, k))
        fields.push("[" + k + "]: " + __inspect_at(v[k], expanded, depth + 1, seen));
    }
    const shown = "[" + String(v) + "]";
    return fields.length === 0 ? shown : shown + " { " + fields.join(", ") + " }";
  }
  return null;
}

function __inspect_at(v: any, expanded: boolean, depth: number, seen: any[]): string {
  if (typeof v === "string") return __inspect_str(v);
  if (typeof v === "number") return Object.is(v, -0) ? "-0" : String(v);
  if (typeof v === "bigint") return String(v) + "n";
  if (typeof v === "symbol") return v.toString();
  if (typeof v === "function") {
    const name: string = v.name;
    return name.length > 0 ? "[Function: " + name + "]" : "[Function (anonymous)]";
  }
  if (v === null || typeof v !== "object") return String(v);
  if (v instanceof Date) return Number.isNaN(v.getTime()) ? "Invalid Date" : v.toISOString();
  if (v instanceof RegExp) return v.toString();
  if (seen.includes(v)) return "[Circular *1]";
  const special = __inspect_special(v, expanded, depth, seen);
  if (special !== null) return special;
  let open = "{";
  let close = "}";
  const name = __ctor_name(v);
  if (Array.isArray(v) || __is_typed(v)) {
    open = "[";
    close = "]";
    if (name !== "Array") open = name + "(" + v.length + ") [";
  } else if (v instanceof Map || v instanceof Set) {
    open = name + "(" + v.size + ") {";
  } else if (name !== "Object") {
    open = name + " {";
  }
  if (!expanded && depth > 2)
    return Array.isArray(v) ? "[Array]" : "[" + (name === "Object" ? "Object" : name) + "]";
  seen.push(v);
  const items = __entries(v, expanded, depth, seen);
  seen.pop();
  if (items.length === 0) return open + close;
  if (expanded) {
    const pad = "  ".repeat(depth + 1);
    return open + "\n" + pad + items.join(",\n" + pad) + "\n" + "  ".repeat(depth) + close;
  }
  return open + " " + items.join(", ") + " " + close;
}

function __inspect(v: unknown, expanded: boolean): string {
  return __inspect_at(v, expanded, 0, []);
}

// the `actual` / `expected` pair each comparison prints in its message
const __readable: Map<string, string> = new Map([
  ["deepStrictEqual", "Expected values to be strictly deep-equal:"],
  ["strictEqual", "Expected values to be strictly equal:"],
  ["strictEqualObject", 'Expected "actual" to be reference-equal to "expected":'],
  ["deepEqual", "Expected values to be loosely deep-equal:"],
  ["notDeepStrictEqual", 'Expected "actual" not to be strictly deep-equal to:'],
  ["notStrictEqual", 'Expected "actual" to be strictly unequal to:'],
  ["notStrictEqualObject", 'Expected "actual" not to be reference-equal to "expected":'],
  ["notDeepEqual", 'Expected "actual" not to be loosely deep-equal to:'],
  ["notIdentical", "Values have same structure but are not reference-equal:"],
  ["notDeepEqualUnequal", "Expected values not to be loosely deep-equal:"],
]);

function __op_text(op: string): string {
  const t = __readable.get(op);
  return t === undefined ? op : t;
}

function __is_obj(v: unknown): boolean {
  return typeof v === "object" && v !== null;
}

// the strict comparisons' message: a header, then the two values
function __diff_message(actual: unknown, expected: unknown, operator: string): string {
  let op = operator;
  if (
    op === "strictEqual" &&
    ((__is_obj(actual) && __is_obj(expected)) ||
      (typeof actual === "function" && typeof expected === "function"))
  )
    op = "strictEqualObject";
  const left = __inspect(actual, true);
  const right = __inspect(expected, true);
  const simple = !left.includes("\n") && !right.includes("\n") && (!__is_obj(actual) || !__is_obj(expected));
  if (simple) {
    let len = left.length + right.length;
    if (typeof actual === "string") len -= 2;
    if (typeof expected === "string") len -= 2;
    if (len <= 12 && (actual !== 0 || expected !== 0)) return __op_text(op) + "\n\n" + left + " !== " + right + "\n";
  } else if (left === right) {
    return __op_text("notIdentical") + "\n\n" + left + "\n";
  }
  // every line of each side, not a line diff
  return __op_text(op) + "\n+ actual - expected\n\n" + __prefixed("+ ", left) + __prefixed("- ", right);
}

function __prefixed(mark: string, text: string): string {
  let out = "";
  for (const line of text.split("\n")) out += mark + line + "\n";
  return out;
}

function __generated(actual: unknown, expected: unknown, operator: string): string {
  if (operator === "deepStrictEqual" || operator === "strictEqual")
    return __diff_message(actual, expected, operator);
  if (operator === "notDeepStrictEqual" || operator === "notStrictEqual") {
    let base = __op_text(operator);
    if (operator === "notStrictEqual" && (__is_obj(actual) || typeof actual === "function"))
      base = __op_text("notStrictEqualObject");
    const res = __inspect(actual, true);
    if (res.includes("\n")) return base + "\n\n" + res + "\n";
    return base + (res.length > 5 ? "\n\n" : " ") + res;
  }
  const res = __inspect(actual, true);
  const other = __inspect(expected, true);
  if (operator === "notDeepEqual" && res === other) return __op_text(operator) + "\n\n" + res;
  if (operator === "deepEqual")
    return __op_text(operator) + "\n\n" + res + "\n\nshould loosely deep-equal\n\n" + other;
  if (operator === "notDeepEqual")
    return __op_text("notDeepEqualUnequal") + "\n\n" + res + "\n\nshould not loosely deep-equal\n\n" + other;
  return res + " " + operator + " " + other;
}

export class AssertionError extends Error {
  code: string = "ERR_ASSERTION";
  actual: unknown;
  expected: unknown;
  operator: string | undefined;
  generatedMessage: boolean;
  constructor(options: AssertionErrorOptions) {
    super(
      options.message !== undefined
        ? String(options.message)
        : __generated(options.actual, options.expected, String(options.operator)),
    );
    this.name = "AssertionError";
    this.actual = options.actual;
    this.expected = options.expected;
    this.operator = options.operator;
    this.generatedMessage = options.message === undefined;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// Node's coded errors carry `code` and print as `Name [CODE]: message`
class __CodedTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// how Node names the type of a value it did not expect
function __type_text(v: unknown): string {
  if (v === null || v === undefined) return String(v);
  if (typeof v === "function") return "function " + (v as any).name;
  if (typeof v === "object") return "an instance of " + __ctor_name(v);
  let shown = __inspect(v, false);
  if (shown.length > 28) shown = shown.slice(0, 25) + "...";
  return "type " + typeof v + " (" + shown + ")";
}

function __received(v: unknown): string {
  return " Received " + __type_text(v);
}

// what a failed check throws: an Error the caller passed as the message,
// else an assertion error with the caller's message or the one the
// comparison generates
function __failure(
  actual: unknown,
  expected: unknown,
  message: AssertMessage | undefined,
  operator: string,
): Error {
  if (message === undefined) return new AssertionError({ actual, expected, operator });
  if (message instanceof Error) return message;
  return new AssertionError({ actual, expected, operator, message });
}
"#;

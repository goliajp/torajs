//! The `internal/util/inspect` module's source, part six: the printf-like
//! `format` behind `util.format` and `util.formatWithOptions`.

pub(super) const SRC: &str = r#"// Node's `util.format`: a printf-like string, the arguments its
// placeholders do not take appended, each inspected unless a string

const __builtin_ctors: string[] = [
  "Object", "Function", "Array", "Number", "Boolean", "String", "Symbol", "Date", "Promise", "RegExp",
  "Error", "AggregateError", "EvalError", "RangeError", "ReferenceError", "SyntaxError", "TypeError",
  "URIError", "ArrayBuffer", "Uint8Array", "Int8Array", "Uint16Array", "Int16Array", "Uint32Array",
  "Int32Array", "Float32Array", "Float64Array", "Uint8ClampedArray", "BigUint64Array", "BigInt64Array",
  "DataView", "Map", "BigInt", "Set", "WeakMap", "WeakSet", "SharedArrayBuffer",
];

// whether `%s` should inspect the object rather than call its own toString
function __builtin_to_string(value: any): boolean {
  if (typeof value.toString !== "function") return true;
  if (Object.prototype.hasOwnProperty.call(value, "toString")) return false;
  let pointer: any = value;
  do {
    pointer = Object.getPrototypeOf(pointer);
  } while (!Object.prototype.hasOwnProperty.call(pointer, "toString"));
  const d: any = Object.getOwnPropertyDescriptor(pointer, "constructor");
  return d !== undefined && typeof d.value === "function" && __builtin_ctors.includes(d.value.name);
}

function __first_line(err: any): string {
  const m = String(err.message);
  const nl = m.indexOf("\n");
  return nl === -1 ? m : m.slice(0, nl);
}

// the message JSON.stringify throws on a cycle, read off one
function __circular_message(): string {
  const a: any = {};
  a.a = a;
  try {
    JSON.stringify(a);
  } catch (err) {
    return __first_line(err);
  }
  return "";
}

function __stringify(v: any): string {
  try {
    return String(JSON.stringify(v));
  } catch (err) {
    if (err instanceof TypeError && __first_line(err) === __circular_message()) return "[Circular]";
    throw err;
  }
}

function __with(opts: any, extra: any): any {
  const out: any = {};
  if (opts !== undefined) {
    for (const k of Object.keys(opts)) out[k] = opts[k];
  }
  for (const k of Object.keys(extra)) out[k] = extra[k];
  return out;
}

export function formatWithOptionsInternal(opts: any, args: any[]): string {
  const first = args[0];
  let a = 0;
  let str = "";
  let join = "";
  if (typeof first === "string") {
    if (args.length === 1) return first;
    let lastPos = 0;
    let tempStr = "";
    for (let i = 0; i < first.length - 1; i++) {
      if (first.charCodeAt(i) !== 37) continue;
      const next = first.charCodeAt(++i);
      if (a + 1 !== args.length) {
        if (next === 115) {
          const arg = args[++a];
          if (typeof arg === "number") tempStr = formatNumber(arg, false);
          else if (typeof arg === "bigint") tempStr = formatBigInt(arg, false);
          else if (typeof arg !== "object" || arg === null || !__builtin_to_string(arg)) tempStr = String(arg);
          else tempStr = inspectWith(arg, __with(opts, { depth: 0, colors: false, compact: 3 }));
        } else if (next === 106) {
          tempStr = __stringify(args[++a]);
        } else if (next === 100) {
          const n = args[++a];
          if (typeof n === "bigint") tempStr = formatBigInt(n, false);
          else if (typeof n === "symbol") tempStr = "NaN";
          else tempStr = formatNumber(Number(n), false);
        } else if (next === 79) {
          tempStr = inspectWith(args[++a], opts);
        } else if (next === 111) {
          tempStr = inspectWith(args[++a], __with(opts, { showHidden: true, showProxy: true, depth: 4 }));
        } else if (next === 105) {
          const n = args[++a];
          if (typeof n === "bigint") tempStr = formatBigInt(n, false);
          else if (typeof n === "symbol") tempStr = "NaN";
          else tempStr = formatNumber(Number.parseInt(n), false);
        } else if (next === 102) {
          const n = args[++a];
          tempStr = typeof n === "symbol" ? "NaN" : formatNumber(Number.parseFloat(n), false);
        } else if (next === 99) {
          a += 1;
          tempStr = "";
        } else if (next === 37) {
          str += first.slice(lastPos, i);
          lastPos = i + 1;
          continue;
        } else {
          continue;
        }
        if (lastPos !== i - 1) str += first.slice(lastPos, i - 1);
        str += tempStr;
        lastPos = i + 1;
      } else if (next === 37) {
        str += first.slice(lastPos, i);
        lastPos = i + 1;
      }
    }
    if (lastPos !== 0) {
      a++;
      join = " ";
      if (lastPos < first.length) str += first.slice(lastPos);
    }
  }
  while (a < args.length) {
    const value = args[a];
    str += join;
    str += typeof value !== "string" ? inspectWith(value, opts) : value;
    join = " ";
    a++;
  }
  return str;
}
"#;

//! The `internal/util/inspect` module's source, part one: the options
//! an inspection runs under, primitives and strings, and the entry
//! points: `inspect` (carrying `custom` and `defaultOptions`), and
//! `formatValue`, which consults a value's `[inspect.custom]` method
//! and marks a value met again further down as `[Circular *n]`. Only
//! other built-in modules import it; `util` and `assert` share it.

pub(super) const SRC: &str = r#"// Node's `util.inspect`: a value as a string, laid out as Node lays it
// out (`compact` 3, `breakLength` 80, `depth` 2 unless the options say
// otherwise), with circular references marked `<ref *n>` /
// `[Circular *n]` and a value's `[inspect.custom]` method consulted.

export const custom: symbol = Symbol.for("nodejs.util.inspect.custom");

export const inspectDefaults: any = {
  showHidden: false,
  depth: 2,
  colors: false,
  customInspect: true,
  showProxy: false,
  maxArrayLength: 100,
  maxStringLength: 10000,
  breakLength: 80,
  compact: 3,
  sorted: false,
  getters: false,
  numericSeparator: false,
};

// how far one inspection has got, and the options it runs under
export class InspectCtx {
  indentationLvl: number = 0;
  seen: any[] = [];
  currentDepth: number = 0;
  // the objects found to be circular, numbered in the order found
  circular: Map<any, number> = new Map();
  showHidden: boolean = false;
  // `null` (no limit) is Infinity here
  depth: number = 2;
  depthIsNull: boolean = false;
  customInspect: boolean = true;
  maxArrayLength: number = 100;
  maxStringLength: number = 10000;
  breakLength: number = 80;
  // `compact: true` is `compactAll`; `false` is 0
  compactAll: boolean = false;
  compact: number = 3;
  sorted: any = false;
  getters: any = false;
  numericSeparator: boolean = false;
  userOptions: any = undefined;
}

const kObjectType = 0;
const kArrayExtrasType = 1;
const kArrayType = 2;

function __set_option(ctx: InspectCtx, key: string, v: any): void {
  if (key === "showHidden") ctx.showHidden = !!v;
  else if (key === "depth") {
    ctx.depthIsNull = v === null;
    ctx.depth = v === null ? Infinity : v;
  } else if (key === "customInspect") ctx.customInspect = !!v;
  else if (key === "maxArrayLength") ctx.maxArrayLength = v === null ? Infinity : v;
  else if (key === "maxStringLength") ctx.maxStringLength = v === null ? Infinity : v;
  else if (key === "breakLength") ctx.breakLength = v;
  else if (key === "compact") {
    ctx.compactAll = v === true;
    ctx.compact = typeof v === "number" ? v : 0;
  } else if (key === "sorted") ctx.sorted = v;
  else if (key === "getters") ctx.getters = v;
  else if (key === "numericSeparator") ctx.numericSeparator = !!v;
}

// a context from the defaults and then the caller's options; a key
// Node does not know is kept for a custom inspect method to read
export function inspectContext(opts: any): InspectCtx {
  const ctx = new InspectCtx();
  for (const k of Object.keys(inspectDefaults)) __set_option(ctx, k, inspectDefaults[k]);
  if (typeof opts === "boolean") ctx.showHidden = opts;
  else if (opts !== null && typeof opts === "object") {
    for (const k of Object.keys(opts)) {
      if (Object.prototype.hasOwnProperty.call(inspectDefaults, k)) __set_option(ctx, k, opts[k]);
      else if (ctx.userOptions === undefined) ctx.userOptions = opts;
    }
  }
  return ctx;
}

// the options a custom inspect method receives
function __user_options(ctx: InspectCtx): any {
  const out: any = {};
  if (ctx.userOptions !== undefined) {
    for (const k of Object.keys(ctx.userOptions)) out[k] = ctx.userOptions[k];
  }
  out.showHidden = ctx.showHidden;
  out.depth = ctx.depthIsNull ? null : ctx.depth;
  out.colors = false;
  out.customInspect = ctx.customInspect;
  out.showProxy = false;
  out.maxArrayLength = ctx.maxArrayLength;
  out.maxStringLength = ctx.maxStringLength;
  out.breakLength = ctx.breakLength;
  out.compact = ctx.compactAll ? true : ctx.compact === 0 ? false : ctx.compact;
  out.sorted = ctx.sorted;
  out.getters = ctx.getters;
  out.numericSeparator = ctx.numericSeparator;
  out.stylize = (s: any): string => String(s);
  return out;
}

const __meta: string[] = [
  "\\x00", "\\x01", "\\x02", "\\x03", "\\x04", "\\x05", "\\x06", "\\x07",
  "\\b", "\\t", "\\n", "\\x0B", "\\f", "\\r", "\\x0E", "\\x0F",
  "\\x10", "\\x11", "\\x12", "\\x13", "\\x14", "\\x15", "\\x16", "\\x17",
  "\\x18", "\\x19", "\\x1A", "\\x1B", "\\x1C", "\\x1D", "\\x1E", "\\x1F",
];

function __meta_of(c: number): string {
  if (c < 32) return __meta[c];
  if (c === 39) return "\\'";
  if (c === 92) return "\\\\";
  return "\\x" + c.toString(16).toUpperCase();
}

// a string in quotes: single unless it holds one, then double, then a
// backtick; control characters and lone surrogates escaped
export function strEscape(str: string): string {
  let quote = "'";
  if (str.includes("'")) {
    if (!str.includes('"')) quote = '"';
    else if (!str.includes("`") && !str.includes("${")) quote = "`";
  }
  const single = quote === "'";
  let result = "";
  let last = 0;
  for (let i = 0; i < str.length; i++) {
    const point = str.charCodeAt(i);
    if ((single && point === 39) || point === 92 || point < 32 || (point > 126 && point < 160)) {
      result += str.slice(last, i) + __meta_of(point);
      last = i + 1;
    } else if (point >= 0xd800 && point <= 0xdfff) {
      if (point <= 0xdbff && i + 1 < str.length) {
        const next = str.charCodeAt(i + 1);
        if (next >= 0xdc00 && next <= 0xdfff) {
          i++;
          continue;
        }
      }
      result += str.slice(last, i) + "\\u" + point.toString(16);
      last = i + 1;
    }
  }
  if (last !== str.length) result += str.slice(last);
  return quote + result + quote;
}

function __add_separator(s: string): string {
  let result = "";
  let i = s.length;
  const start = s.startsWith("-") ? 1 : 0;
  for (; i >= start + 4; i -= 3) result = "_" + s.slice(i - 3, i) + result;
  return i === s.length ? s : s.slice(0, i) + result;
}

function __add_separator_end(s: string): string {
  let result = "";
  let i = 0;
  for (; i < s.length - 3; i += 3) result += s.slice(i, i + 3) + "_";
  return i === 0 ? s : result + s.slice(i);
}

export function formatNumber(n: number, separator: boolean): string {
  if (!separator) return Object.is(n, -0) ? "-0" : String(n);
  const integer = Math.trunc(n);
  const s = String(integer);
  if (integer === n) {
    if (!Number.isFinite(n) || s.includes("e")) return s;
    return __add_separator(s);
  }
  if (Number.isNaN(n)) return s;
  return __add_separator(s) + "." + __add_separator_end(String(n).slice(s.length + 1));
}

export function formatBigInt(n: bigint, separator: boolean): string {
  const s = String(n);
  return (separator ? __add_separator(s) : s) + "n";
}

export function formatPrimitive(v: any, ctx: InspectCtx): string {
  if (typeof v === "string") {
    let trailer = "";
    let s: string = v;
    if (s.length > ctx.maxStringLength) {
      const remaining = s.length - ctx.maxStringLength;
      s = s.slice(0, ctx.maxStringLength);
      trailer = "... " + remaining + " more character" + (remaining > 1 ? "s" : "");
    }
    if (!ctx.compactAll && s.length > 16 && s.length > ctx.breakLength - ctx.indentationLvl - 4) {
      const lines = s.split(/(?<=\n)/);
      return lines.map((line: string) => strEscape(line)).join(" +\n" + " ".repeat(ctx.indentationLvl + 2)) + trailer;
    }
    return strEscape(s) + trailer;
  }
  if (typeof v === "number") return formatNumber(v, ctx.numericSeparator);
  if (typeof v === "bigint") return formatBigInt(v, ctx.numericSeparator);
  if (typeof v === "symbol") return v.toString();
  return String(v);
}

export function formatValue(ctx: InspectCtx, value: any, recurseTimes: number, typedArray: boolean): string {
  if (typeof value !== "object" && typeof value !== "function") return formatPrimitive(value, ctx);
  if (value === null) return "null";
  if (ctx.customInspect) {
    const maybeCustom = value[custom];
    if (
      typeof maybeCustom === "function" &&
      maybeCustom !== inspect &&
      !(value.constructor && value.constructor.prototype === value)
    ) {
      const depth = ctx.depthIsNull ? null : ctx.depth - recurseTimes;
      const ret = maybeCustom.call(value, depth, __user_options(ctx), inspect);
      if (ret !== value) {
        if (typeof ret !== "string") return formatValue(ctx, ret, recurseTimes, false);
        return ret.split("\n").join("\n" + " ".repeat(ctx.indentationLvl));
      }
    }
  }
  if (ctx.seen.includes(value)) {
    let index = 0;
    const known = ctx.circular.get(value);
    if (known === undefined) {
      index = ctx.circular.size + 1;
      ctx.circular.set(value, index);
    } else {
      index = known;
    }
    return "[Circular *" + index + "]";
  }
  return formatRaw(ctx, value, recurseTimes, typedArray);
}

// the public `inspect`, carrying `custom` and `defaultOptions` as Node's does
export const inspect = (() => {
  const inspect = function inspect(value: any, opts?: any, depth?: any, colors?: any): string {
    const ctx = inspectContext(opts);
    if (depth !== undefined) __set_option(ctx, "depth", depth);
    return formatValue(ctx, value, 0, false);
  };
  inspect.custom = custom;
  inspect.defaultOptions = inspectDefaults;
  return inspect;
})();

// `inspect` for a value under options already gathered
export function inspectWith(value: any, opts: any): string {
  return formatValue(inspectContext(opts), value, 0, false);
}
"#;

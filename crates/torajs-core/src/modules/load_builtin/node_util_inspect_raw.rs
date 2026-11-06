//! The `internal/util/inspect` module's source, part two: an object's
//! constructor name and own keys, one property as `key: value`, and the
//! entries of arrays, typed arrays, sets, maps and array buffers.

pub(super) const SRC: &str = r#"// how an object prints: its constructor's name or the brackets that
// stand for its kind, then its entries, joined on one line where they
// fit and one per line where they do not

function __is_instance(v: any, ctor: any): boolean {
  try {
    return v instanceof ctor;
  } catch {
    return false;
  }
}

// the name of the first constructor up the prototype chain that `obj`
// is an instance of; null for an object without a prototype
export function constructorName(obj: any): string | null {
  let cur: any = obj;
  let first = true;
  let firstProto: any = undefined;
  while (cur !== null && cur !== undefined) {
    const d: any = Object.getOwnPropertyDescriptor(cur, "constructor");
    if (d !== undefined && typeof d.value === "function" && d.value.name !== "" && __is_instance(obj, d.value))
      return String(d.value.name);
    cur = Object.getPrototypeOf(cur);
    if (first) {
      firstProto = cur;
      first = false;
    }
  }
  if (firstProto === null) return null;
  return "Object";
}

function __tag_of(v: any): string {
  return Object.prototype.toString.call(v).slice(8, -1);
}

export function getPrefix(constructor: string | null, tag: string, fallback: string, size: string): string {
  if (constructor === null) {
    if (tag !== "" && fallback !== tag) return "[" + fallback + size + ": null prototype] [" + tag + "] ";
    return "[" + fallback + size + ": null prototype] ";
  }
  if (tag !== "" && constructor !== tag) return constructor + size + " [" + tag + "] ";
  return constructor + size + " ";
}

function __is_index(k: string): boolean {
  if (k.length === 0 || k.length > 10) return false;
  for (let i = 0; i < k.length; i++) {
    const c = k.charCodeAt(i);
    if (c < 48 || c > 57) return false;
  }
  return k === "0" || k.charCodeAt(0) !== 48;
}

// own keys: the enumerable ones, or with `showHidden` all of them,
// then the symbols under the same rule
function __keys(value: any, showHidden: boolean, nonIndex: boolean): any[] {
  const names: string[] = showHidden ? Object.getOwnPropertyNames(value) : Object.keys(value);
  const keys: any[] = nonIndex ? names.filter((k: string) => !__is_index(k)) : names;
  for (const s of Object.getOwnPropertySymbols(value)) {
    if (showHidden || Object.prototype.propertyIsEnumerable.call(value, s)) keys.push(s);
  }
  return keys;
}

// a key's text with the characters a quoted string escapes escaped,
// without the quotes
function __escape_bare(s: string): string {
  let out = "";
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c < 32 || c === 39 || c === 92 || (c > 126 && c < 160)) out += __meta_of(c);
    else out += s.charAt(i);
  }
  return out;
}

const __key_re = /^[a-zA-Z_][a-zA-Z_0-9]*$/;

export function formatProperty(ctx: InspectCtx, value: any, recurseTimes: number, key: any, type: number): string {
  let str = "";
  let extra = " ";
  let desc: any = Object.getOwnPropertyDescriptor(value, key);
  if (desc === undefined) desc = { value: value[key], enumerable: false };
  if (desc.value !== undefined) {
    const diff = !ctx.compactAll || type !== kObjectType ? 2 : 3;
    ctx.indentationLvl += diff;
    str = formatValue(ctx, desc.value, recurseTimes, false);
    if (diff === 3 && ctx.breakLength < str.length) extra = "\n" + " ".repeat(ctx.indentationLvl);
    ctx.indentationLvl -= diff;
  } else if (desc.get !== undefined) {
    const label = desc.set !== undefined ? "Getter/Setter" : "Getter";
    const g = ctx.getters;
    if (g && (g === true || (g === "get" && desc.set === undefined) || (g === "set" && desc.set !== undefined))) {
      try {
        const tmp = desc.get.call(value);
        ctx.indentationLvl += 2;
        if (tmp === null) str = "[" + label + ": null]";
        else if (typeof tmp === "object") str = "[" + label + "] " + formatValue(ctx, tmp, recurseTimes, false);
        else str = "[" + label + ": " + formatPrimitive(tmp, ctx) + "]";
        ctx.indentationLvl -= 2;
      } catch (err) {
        str = "[" + label + ": <Inspection threw (" + String((err as any).message) + ")>]";
      }
    } else {
      str = "[" + label + "]";
    }
  } else if (desc.set !== undefined) {
    str = "[Setter]";
  } else {
    str = "undefined";
  }
  if (type === kArrayType) return str;
  let name = "";
  if (typeof key === "symbol") {
    const tmp = __escape_bare(key.toString());
    name = desc.enumerable === false ? "[" + tmp + "]" : tmp;
  } else if (key === "__proto__") name = "['__proto__']";
  else if (desc.enumerable === false) name = "[" + __escape_bare(String(key)) + "]";
  else if (__key_re.test(key)) name = key;
  else name = strEscape(key);
  return name + ":" + extra + str;
}

function __remaining(n: number): string {
  return "... " + n + " more item" + (n > 1 ? "s" : "");
}

function __format_array(ctx: InspectCtx, value: any, recurseTimes: number): string[] {
  const len = Math.min(Math.max(0, ctx.maxArrayLength), value.length);
  const remaining = value.length - len;
  const output: string[] = [];
  let holes = 0;
  for (let i = 0; i < len; i++) {
    if (!Object.prototype.hasOwnProperty.call(value, i)) {
      holes++;
      continue;
    }
    if (holes > 0) {
      output.push("<" + holes + " empty item" + (holes > 1 ? "s" : "") + ">");
      holes = 0;
    }
    output.push(formatProperty(ctx, value, recurseTimes, i, kArrayType));
  }
  if (holes > 0) output.push("<" + holes + " empty item" + (holes > 1 ? "s" : "") + ">");
  if (remaining > 0) output.push(__remaining(remaining));
  return output;
}

function __format_typed(ctx: InspectCtx, value: any, recurseTimes: number): string[] {
  const max = Math.min(Math.max(0, ctx.maxArrayLength), value.length);
  const output: string[] = [];
  for (let i = 0; i < max; i++) {
    const el = value[i];
    output.push(typeof el === "number" ? formatNumber(el, ctx.numericSeparator) : formatBigInt(el, ctx.numericSeparator));
  }
  if (value.length > max) output.push(__remaining(value.length - max));
  if (ctx.showHidden) {
    ctx.indentationLvl += 2;
    for (const key of ["BYTES_PER_ELEMENT", "length", "byteLength", "byteOffset", "buffer"])
      output.push("[" + key + "]: " + formatValue(ctx, value[key], recurseTimes, true));
    ctx.indentationLvl -= 2;
  }
  return output;
}

function __format_set(ctx: InspectCtx, value: any, recurseTimes: number): string[] {
  const max = Math.min(Math.max(0, ctx.maxArrayLength), value.size);
  const output: string[] = [];
  ctx.indentationLvl += 2;
  let i = 0;
  for (const v of value) {
    if (i >= max) break;
    output.push(formatValue(ctx, v, recurseTimes, false));
    i++;
  }
  if (value.size > max) output.push(__remaining(value.size - max));
  ctx.indentationLvl -= 2;
  return output;
}

function __format_map(ctx: InspectCtx, value: any, recurseTimes: number): string[] {
  const max = Math.min(Math.max(0, ctx.maxArrayLength), value.size);
  const output: string[] = [];
  ctx.indentationLvl += 2;
  let i = 0;
  for (const entry of value) {
    if (i >= max) break;
    output.push(formatValue(ctx, entry[0], recurseTimes, false) + " => " + formatValue(ctx, entry[1], recurseTimes, false));
    i++;
  }
  if (value.size > max) output.push(__remaining(value.size - max));
  ctx.indentationLvl -= 2;
  return output;
}

function __format_buffer(ctx: InspectCtx, value: any): string[] {
  const bytes = new Uint8Array(value);
  const n = Math.min(ctx.maxArrayLength, bytes.length);
  let str = "";
  for (let i = 0; i < n; i++) {
    if (i > 0) str += " ";
    str += (bytes[i] < 16 ? "0" : "") + bytes[i].toString(16);
  }
  const remaining = bytes.length - ctx.maxArrayLength;
  if (remaining > 0) str += " ... " + remaining + " more byte" + (remaining > 1 ? "s" : "");
  return ["[Uint8Contents]: <" + str + ">"];
}
"#;

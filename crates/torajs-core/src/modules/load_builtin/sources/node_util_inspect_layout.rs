//! The `internal/util/inspect` module's source, part four: `formatRaw`,
//! which picks an object's braces and entries by its kind, and the
//! layout of those entries: on one line where they fit `breakLength`,
//! numbers grouped into columns, one entry per line otherwise.

pub(super) const SRC: &str = r#"// an object's kind, base and braces, then its entries laid out

const __boxed_kinds: string[] = ["Number", "String", "Boolean", "BigInt", "Symbol"];

export function formatRaw(ctx: InspectCtx, value: any, recurseTimes: number, typedArray: boolean): string {
  const constructor = constructorName(value);
  const kind = __tag_of(value);
  const rawTag: any = value[Symbol.toStringTag];
  // an own enumerable tag prints with the keys instead
  const tag: string =
    typeof rawTag === "string" && (rawTag === "" || !Object.prototype.propertyIsEnumerable.call(value, Symbol.toStringTag))
      ? rawTag
      : "";
  let base = "";
  let keys: any[] = [];
  let open = "{";
  let close = "}";
  let extrasType = kObjectType;
  let entries = 0;
  const isTyped = ArrayBuffer.isView(value) && !(value instanceof DataView);
  if (Array.isArray(value)) {
    const prefix = constructor !== "Array" || tag !== "" ? getPrefix(constructor, tag, "Array", "(" + value.length + ")") : "";
    keys = __keys(value, ctx.showHidden, true);
    open = prefix + "[";
    close = "]";
    if (value.length === 0 && keys.length === 0) return open + "]";
    extrasType = kArrayExtrasType;
    entries = 1;
  } else if (value instanceof Set) {
    const prefix = getPrefix(constructor, tag, "Set", "(" + value.size + ")");
    keys = __keys(value, ctx.showHidden, false);
    if (value.size === 0 && keys.length === 0) return prefix + "{}";
    open = prefix + "{";
    entries = 2;
  } else if (value instanceof Map) {
    const prefix = getPrefix(constructor, tag, "Map", "(" + value.size + ")");
    keys = __keys(value, ctx.showHidden, false);
    if (value.size === 0 && keys.length === 0) return prefix + "{}";
    open = prefix + "{";
    entries = 3;
  } else if (isTyped) {
    keys = __keys(value, ctx.showHidden, true);
    const prefix = getPrefix(constructor, tag, kind, "(" + value.length + ")");
    open = prefix + "[";
    close = "]";
    if (value.length === 0 && keys.length === 0 && !ctx.showHidden) return open + "]";
    extrasType = kArrayExtrasType;
    entries = 4;
  } else {
    keys = __keys(value, ctx.showHidden, false);
    if (typeof value === "function") {
      base = functionBase(value, constructor, tag);
      if (keys.length === 0) return base;
    } else if (constructor === "Object") {
      if (kind === "Arguments") open = "[Arguments] {";
      else if (tag !== "") open = getPrefix(constructor, tag, "Object", "") + "{";
      if (keys.length === 0) return open + "}";
    } else if (value instanceof RegExp) {
      base = RegExp.prototype.toString.call(value);
      const prefix = getPrefix(constructor, tag, "RegExp", "");
      if (prefix !== "RegExp ") base = prefix + base;
      if (keys.length === 0 || recurseTimes > ctx.depth) return base;
    } else if (value instanceof Date) {
      const t = value.getTime();
      base = Number.isNaN(t) ? "Invalid Date" : value.toISOString();
      const prefix = getPrefix(constructor, tag, "Date", "");
      if (prefix !== "Date ") base = prefix + base;
      if (keys.length === 0) return base;
    } else if (value instanceof Error) {
      base = formatError(value, constructor, tag, ctx, keys);
      if (keys.length === 0) return base;
    } else if (kind === "ArrayBuffer" || kind === "SharedArrayBuffer") {
      const prefix = getPrefix(constructor, tag, kind, "");
      if (typedArray) {
        if (keys.length === 0) return prefix + "{ byteLength: " + formatNumber(value.byteLength, false) + " }";
      } else {
        entries = 5;
      }
      open = prefix + "{";
      keys.unshift("byteLength");
    } else if (value instanceof DataView) {
      open = getPrefix(constructor, tag, "DataView", "") + "{";
      keys.unshift("byteLength", "byteOffset", "buffer");
    } else if (kind === "WeakSet" || kind === "WeakMap") {
      open = getPrefix(constructor, tag, kind, "") + "{";
      entries = 6;
    } else if (__boxed_kinds.includes(kind)) {
      base = boxedBase(value, ctx, keys, constructor, tag, kind);
      if (keys.length === 0) return base;
    } else {
      if (keys.length === 0) return getPrefix(constructor, tag, "Object", "") + "{}";
      open = getPrefix(constructor, tag, "Object", "") + "{";
    }
  }
  if (recurseTimes > ctx.depth) {
    let name = getPrefix(constructor, tag, "Object", "").slice(0, -1);
    if (constructor !== null) name = "[" + name + "]";
    return name;
  }
  recurseTimes += 1;
  ctx.seen.push(value);
  ctx.currentDepth = recurseTimes;
  let output: string[] = [];
  if (entries === 1) output = __format_array(ctx, value, recurseTimes);
  else if (entries === 2) output = __format_set(ctx, value, recurseTimes);
  else if (entries === 3) output = __format_map(ctx, value, recurseTimes);
  else if (entries === 4) output = __format_typed(ctx, value, recurseTimes);
  else if (entries === 5) output = __format_buffer(ctx, value);
  else if (entries === 6) output = ["<items unknown>"];
  for (const k of keys) output.push(formatProperty(ctx, value, recurseTimes, k, extrasType));
  {
    const index = ctx.circular.get(value);
    if (index !== undefined) {
      const reference = "<ref *" + index + ">";
      if (!ctx.compactAll) base = base === "" ? reference : reference + " " + base;
      else open = reference + " " + open;
    }
  }
  ctx.seen.pop();
  if (ctx.sorted) {
    const cmp = ctx.sorted === true ? undefined : ctx.sorted;
    if (extrasType === kObjectType) output.sort(cmp);
    else if (keys.length > 1) {
      const tail = output.slice(output.length - keys.length).sort(cmp);
      output.splice(output.length - keys.length, keys.length, ...tail);
    }
  }
  return reduceToSingleString(ctx, output, base, open, close, extrasType, recurseTimes, value);
}

function __below_break_length(ctx: InspectCtx, output: string[], start: number, base: string): boolean {
  let total = output.length + start;
  if (total + output.length > ctx.breakLength) return false;
  for (const s of output) {
    total += s.length;
    if (total > ctx.breakLength) return false;
  }
  return base === "" || !base.includes("\n");
}

export function reduceToSingleString(
  ctx: InspectCtx,
  output: string[],
  base: string,
  open: string,
  close: string,
  extrasType: number,
  recurseTimes: number,
  value: any,
): string {
  if (!ctx.compactAll) {
    if (ctx.compact >= 1) {
      const entries = output.length;
      if (extrasType === kArrayExtrasType && entries > 6) output = __group_array_elements(ctx, output, value);
      if (ctx.currentDepth - recurseTimes < ctx.compact && entries === output.length) {
        const start = output.length + ctx.indentationLvl + open.length + base.length + 10;
        if (__below_break_length(ctx, output, start, base)) {
          const joined = output.join(", ");
          if (!joined.includes("\n")) return (base !== "" ? base + " " : "") + open + " " + joined + " " + close;
        }
      }
    }
    const indentation = "\n" + " ".repeat(ctx.indentationLvl);
    return (base !== "" ? base + " " : "") + open + indentation + "  " + output.join("," + indentation + "  ") + indentation + close;
  }
  if (__below_break_length(ctx, output, 0, base)) return open + (base !== "" ? " " + base : "") + " " + output.join(", ") + " " + close;
  const indentation = " ".repeat(ctx.indentationLvl);
  const ln = base === "" && open.length === 1 ? " " : (base !== "" ? " " + base : "") + "\n" + indentation + "  ";
  return open + ln + output.join(",\n" + indentation + "  ") + " " + close;
}

function __group_array_elements(ctx: InspectCtx, output: string[], value: any): string[] {
  let totalLength = 0;
  let maxLength = 0;
  let outputLength = output.length;
  if (ctx.maxArrayLength < output.length) outputLength--;
  const separatorSpace = 2;
  const dataLen: number[] = [];
  for (let i = 0; i < outputLength; i++) {
    const len = output[i].length;
    dataLen.push(len);
    totalLength += len + separatorSpace;
    if (maxLength < len) maxLength = len;
  }
  const actualMax = maxLength + separatorSpace;
  if (actualMax * 3 + ctx.indentationLvl < ctx.breakLength && (totalLength / actualMax > 5 || maxLength <= 6)) {
    const averageBias = Math.sqrt(actualMax - totalLength / output.length);
    const biasedMax = Math.max(actualMax - 3 - averageBias, 1);
    const columns = Math.min(
      Math.round(Math.sqrt(2.5 * biasedMax * outputLength) / biasedMax),
      Math.floor((ctx.breakLength - ctx.indentationLvl) / actualMax),
      ctx.compact * 4,
      15,
    );
    if (columns <= 1) return output;
    const tmp: string[] = [];
    const maxLineLength: number[] = [];
    for (let i = 0; i < columns; i++) {
      let lineLength = 0;
      for (let j = i; j < output.length; j += columns) {
        if (dataLen[j] > lineLength) lineLength = dataLen[j];
      }
      maxLineLength.push(lineLength + separatorSpace);
    }
    let padStart = true;
    if (value !== undefined) {
      for (let i = 0; i < output.length; i++) {
        if (typeof value[i] !== "number" && typeof value[i] !== "bigint") {
          padStart = false;
          break;
        }
      }
    }
    for (let i = 0; i < outputLength; i += columns) {
      const max = Math.min(i + columns, outputLength);
      let str = "";
      let j = i;
      for (; j < max - 1; j++) {
        const cell = output[j] + ", ";
        str += padStart ? cell.padStart(maxLineLength[j - i], " ") : cell.padEnd(maxLineLength[j - i], " ");
      }
      if (padStart) str += output[j].padStart(maxLineLength[j - i] - separatorSpace, " ");
      else str += output[j];
      tmp.push(str);
    }
    if (ctx.maxArrayLength < output.length) tmp.push(output[outputLength]);
    return tmp;
  }
  return output;
}
"#;

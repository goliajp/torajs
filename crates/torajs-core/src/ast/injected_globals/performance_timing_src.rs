//! User Timing Level 3 over the injected `performance` object:
//! `PerformanceEntry`, `PerformanceMark` and `PerformanceMeasure`
//! (declared as `$ENTRY`, `$MARK`, `$MEASURE`), the performance entry
//! buffer, and the members `mark`, `measure`, `clearMarks`,
//! `clearMeasures` and the three `getEntries` reads.
//!
//! The buffer keeps the entries in the order they were added, and a
//! read sorts a copy by `startTime` (a stable sort, so entries with the
//! same time stay in that order); "the most recent mark" of a name is
//! the last one added. A `detail` other than `null` / `undefined` is
//! stored as `structuredClone` answers it, and a mark's or a measure's
//! `toJSON()` includes it, as bun and the browsers answer. A mark name
//! that names no mark is a `SyntaxError` DOMException, a negative time
//! a TypeError. The `PerformanceTiming` attribute names a window
//! reserves are not reserved: there is no window.

/// The members [`MEMBERS_SRC`] adds to the `performance` class.
pub(super) const MEMBERS_SRC: &str = r#"  mark(markName: string, markOptions?: any): $MARK {
    const m: $MARK = new $MARK(markName, markOptions);
    __perf_entries.push(m);
    return m;
  }
  measure(measureName: string, startOrMeasureOptions?: any, endMark?: any): $MEASURE {
    const m: $MEASURE = __perf_measure(String(measureName), startOrMeasureOptions, endMark);
    __perf_entries.push(m);
    return m;
  }
  clearMarks(markName?: any): void {
    __perf_clear("mark", markName);
  }
  clearMeasures(measureName?: any): void {
    __perf_clear("measure", measureName);
  }
  getEntries(): $ENTRY[] {
    return __perf_sorted((e: $ENTRY): boolean => true);
  }
  getEntriesByType(type: string): $ENTRY[] {
    const t: string = String(type);
    return __perf_sorted((e: $ENTRY): boolean => e.entryType === t);
  }
  getEntriesByName(name: string, type?: string): $ENTRY[] {
    const n: string = String(name);
    const t: any = type === undefined ? undefined : String(type);
    return __perf_sorted((e: $ENTRY): boolean => e.name === n && (t === undefined || e.entryType === t));
  }
"#;

/// The entry classes, the buffer and the algorithms the members run.
/// The two constructors a program cannot call default every parameter,
/// so a call with none reaches their TypeError.
pub(super) const SRC: &str = r#"
const __perf_token: any = {};
class $ENTRY {
  #name: string;
  #entryType: string;
  #startTime: number;
  #duration: number;
  constructor(token: any = undefined, name: string = "", entryType: string = "", startTime: number = 0, duration: number = 0) {
    if (token !== __perf_token) {
      throw new TypeError("Illegal constructor");
    }
    this.#name = name;
    this.#entryType = entryType;
    this.#startTime = startTime;
    this.#duration = duration;
  }
  get name(): string {
    return this.#name;
  }
  get entryType(): string {
    return this.#entryType;
  }
  get startTime(): number {
    return this.#startTime;
  }
  get duration(): number {
    return this.#duration;
  }
  toJSON(): any {
    return { name: this.#name, entryType: this.#entryType, startTime: this.#startTime, duration: this.#duration };
  }
  static {
    Object.defineProperty($ENTRY.prototype, Symbol.toStringTag, { value: "PerformanceEntry", configurable: true });
  }
}
class $MARK extends $ENTRY {
  #detail: any;
  constructor(markName: string, markOptions?: any) {
    super(__perf_token, String(markName), "mark", __perf_mark_start(markOptions), 0);
    this.#detail = __perf_mark_detail;
    __perf_mark_detail = null;
  }
  get detail(): any {
    return this.#detail;
  }
  toJSON(): any {
    return { name: this.name, entryType: this.entryType, startTime: this.startTime, duration: this.duration, detail: this.#detail };
  }
  static {
    Object.defineProperty($MARK.prototype, Symbol.toStringTag, { value: "PerformanceMark", configurable: true });
  }
}
class $MEASURE extends $ENTRY {
  #detail: any;
  constructor(token: any = undefined, name: string = "", startTime: number = 0, duration: number = 0, detail: any = null) {
    super(token, name, "measure", startTime, duration);
    this.#detail = detail;
  }
  get detail(): any {
    return this.#detail;
  }
  toJSON(): any {
    return { name: this.name, entryType: this.entryType, startTime: this.startTime, duration: this.duration, detail: this.#detail };
  }
  static {
    Object.defineProperty($MEASURE.prototype, Symbol.toStringTag, { value: "PerformanceMeasure", configurable: true });
  }
}
const __perf_entries: $ENTRY[] = [];
// the detail a mark's options convert to, read with its start time
let __perf_mark_detail: any = null;
function __perf_mark_start(markOptions: any): number {
  const opts: any = __perf_dict(markOptions, "PerformanceMarkOptions");
  const detail: any = opts.detail;
  const startTime: any = opts.startTime;
  const start: number = startTime === undefined ? performance.now() : __perf_time(startTime, "startTime");
  __perf_mark_detail = __perf_detail(detail);
  return start;
}
function __perf_dict(v: any, what: string): any {
  if (v === undefined || v === null) {
    return {};
  }
  if (typeof v !== "object" && typeof v !== "function") {
    throw new TypeError("The " + what + " argument is not an object");
  }
  return v;
}
function __perf_double(v: any, what: string): number {
  const t: number = Number(v);
  if (!Number.isFinite(t)) {
    throw new TypeError(what + " is not a finite number");
  }
  return t;
}
function __perf_time(v: any, what: string): number {
  const t: number = __perf_double(v, what);
  if (t < 0) {
    throw new TypeError(what + " cannot be negative");
  }
  return t;
}
function __perf_detail(v: any): any {
  return v === undefined || v === null ? null : structuredClone(v);
}
// a `(DOMString or DOMHighResTimeStamp)` member: a number stays one
function __perf_point_value(v: any): any {
  if (v === undefined || typeof v === "number") {
    return v;
  }
  return String(v);
}
function __perf_point(v: any): number {
  if (typeof v === "number") {
    return __perf_time(v, "The timestamp");
  }
  const name: string = String(v);
  for (let i = __perf_entries.length - 1; i >= 0; i--) {
    const e: $ENTRY = __perf_entries[i];
    if (e.entryType === "mark" && e.name === name) {
      return e.startTime;
    }
  }
  throw __DOMException_new("The mark '" + name + "' does not exist.", "SyntaxError");
}
function __perf_measure(name: string, opts: any, endMark: any): $MEASURE {
  const dict: boolean = opts === undefined || opts === null || typeof opts === "object" || typeof opts === "function";
  const o: any = dict ? __perf_dict(opts, "PerformanceMeasureOptions") : {};
  // the dictionary's members convert in the order of their names
  const rawDetail: any = o.detail;
  const rawDuration: any = o.duration;
  const duration: any = rawDuration === undefined ? undefined : __perf_double(rawDuration, "duration");
  const end: any = __perf_point_value(o.end);
  const start: any = __perf_point_value(o.start);
  if (dict && (start !== undefined || end !== undefined || duration !== undefined || rawDetail !== undefined)) {
    if (endMark !== undefined) {
      throw new TypeError("endMark cannot be given with a non-empty PerformanceMeasureOptions");
    }
    if (start === undefined && end === undefined) {
      throw new TypeError("A non-empty PerformanceMeasureOptions needs start or end");
    }
    if (start !== undefined && duration !== undefined && end !== undefined) {
      throw new TypeError("start, end and duration cannot all be given");
    }
  }
  let endTime: number = 0;
  if (endMark !== undefined) {
    endTime = __perf_point(String(endMark));
  } else if (end !== undefined) {
    endTime = __perf_point(end);
  } else if (start !== undefined && duration !== undefined) {
    endTime = __perf_point(start) + duration;
  } else {
    endTime = performance.now();
  }
  let startTime: number = 0;
  if (start !== undefined) {
    startTime = __perf_point(start);
  } else if (duration !== undefined && end !== undefined) {
    startTime = endTime - duration;
  } else if (!dict) {
    startTime = __perf_point(String(opts));
  }
  const detail: any = __perf_detail(rawDetail);
  return new $MEASURE(__perf_token, name, startTime, endTime - startTime, detail);
}
function __perf_clear(type: string, name: any): void {
  const n: any = name === undefined ? undefined : String(name);
  let k: number = 0;
  for (let i = 0; i < __perf_entries.length; i++) {
    const e: $ENTRY = __perf_entries[i];
    if (e.entryType === type && (n === undefined || e.name === n)) {
      continue;
    }
    __perf_entries[k] = e;
    k++;
  }
  __perf_entries.length = k;
}
function __perf_sorted(keep: (e: $ENTRY) => boolean): $ENTRY[] {
  const out: $ENTRY[] = __perf_entries.filter(keep);
  out.sort((a: $ENTRY, b: $ENTRY): number => a.startTime - b.startTime);
  return out;
}
"#;

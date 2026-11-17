//! The TypeScript every injected stream group shares (WHATWG Streams
//! §8, "Abstract operations": queue-with-sizes, the strategy
//! dictionary, promise helpers), and the two queuing strategy classes
//! (§7.2, §7.3), each injected only for a program that reads its name.
//!
//! "A promise resolved with x" is a new promise resolved with x, not
//! `Promise.resolve(x)`, which answers x itself when x is a promise and
//! so settles two microtask turns earlier. "Set [[PromiseIsHandled]]"
//! is a no-op rejection reaction, which settles nothing the program can
//! observe. `$TS_DIRECT1` and `$TS_DIRECT0` are where a transform
//! stream's side calls its algorithm without the wrapping promise, when
//! the program has the transform group.

pub(super) const QUEUE_SRC: &str = r#"
function __rs_resolved(x: any): Promise<any> {
  const cap: any = Promise.withResolvers();
  const f: any = cap.resolve;
  f(x);
  return cap.promise;
}
function __rs_noop(e: any): void {}
function __rs_handled(p: Promise<any>): void {
  p.catch(__rs_noop);
}
function __rs_undefined(v: any): any {
  return undefined;
}
function __rs_call(f: any, self: any, arg: any): Promise<any> {
  if (f === undefined) {
    return __rs_resolved(undefined);
  }
$TS_DIRECT1  try {
    return __rs_resolved(Reflect.apply(f, self, [arg]));
  } catch (e) {
    return Promise.reject(e);
  }
}
function __rs_call0(f: any, self: any): Promise<any> {
  if (f === undefined) {
    return __rs_resolved(undefined);
  }
$TS_DIRECT0  try {
    return __rs_resolved(Reflect.apply(f, self, []));
  } catch (e) {
    return Promise.reject(e);
  }
}
function __rs_callable(dict: any, name: string, what: string): any {
  const f: any = dict[name];
  if (f !== undefined && typeof f !== "function") {
    throw new TypeError(what + "." + name + " must be a function");
  }
  return f;
}
function __rs_dict(v: any, what: string): boolean {
  if (v === undefined || v === null) {
    return false;
  }
  if (typeof v !== "object" && typeof v !== "function") {
    throw new TypeError(what + " must be an object");
  }
  return true;
}
function __rs_strategy(strategy: any): any[] {
  if (!__rs_dict(strategy, "strategy")) {
    return [undefined, undefined];
  }
  const h: any = strategy.highWaterMark;
  const hwm: any = h === undefined ? undefined : Number(h);
  return [hwm, __rs_callable(strategy, "size", "strategy")];
}
function __rs_hwm(hwm: any, d: number): number {
  if (hwm === undefined) {
    return d;
  }
  const n: number = hwm;
  if (Number.isNaN(n) || n < 0) {
    throw new RangeError("highWaterMark must be a non-negative number");
  }
  return n;
}
function __rs_size(size: any, chunk: any): number {
  if (size === undefined) {
    return 1;
  }
  return Number(Reflect.apply(size, undefined, [chunk]));
}
class __RSQueue {
  queue: any[] = [];
  sizes: any[] = [];
  total: number = 0;
}
function __rs_enqueue(q: __RSQueue, v: any, size: number): void {
  if (Number.isNaN(size) || size < 0 || size === Infinity) {
    throw new RangeError("The chunk size must be a finite, non-negative number");
  }
  q.queue.push(v);
  q.sizes.push(size);
  q.total += size;
}
function __rs_dequeue(q: __RSQueue): any {
  const v: any = q.queue.shift();
  const size: number = q.sizes.shift();
  q.total -= size;
  if (q.total < 0) {
    q.total = 0;
  }
  return v;
}
function __rs_reset(q: __RSQueue): void {
  q.queue = [];
  q.sizes = [];
  q.total = 0;
}
class __RSSlot {
  promise: Promise<any>;
  res: any;
  rej: any;
  pending: boolean = true;
  constructor() {
    const cap: any = Promise.withResolvers();
    this.promise = cap.promise;
    this.res = cap.resolve;
    this.rej = cap.reject;
  }
}
function __rs_slot_resolve(p: __RSSlot, v: any): void {
  if (p.pending) {
    p.pending = false;
    const f: any = p.res;
    f(v);
  }
}
function __rs_slot_reject(p: __RSSlot, e: any): void {
  if (p.pending) {
    p.pending = false;
    const f: any = p.rej;
    f(e);
  }
}
function __rs_slot_resolved(): __RSSlot {
  const p = new __RSSlot();
  __rs_slot_resolve(p, undefined);
  return p;
}
function __rs_slot_rejected(e: any): __RSSlot {
  const p = new __RSSlot();
  __rs_slot_reject(p, e);
  __rs_handled(p.promise);
  return p;
}
"#;

/// `CountQueuingStrategy`: every instance's `size` is the same function.
pub(super) const COUNT_SRC: &str = r#"
const __rs_count_size: any = (chunk?: any): number => 1;
class $COUNTQ {
  #hwm: number;
  constructor(init: any) {
    if (init !== undefined && init !== null && typeof init !== "object" && typeof init !== "function") {
      throw new TypeError("Failed to construct 'CountQueuingStrategy': init must be an object");
    }
    const h: any = init === undefined || init === null ? undefined : init.highWaterMark;
    if (h === undefined) {
      throw new TypeError("Failed to construct 'CountQueuingStrategy': Missing required 'highWaterMark' property.");
    }
    this.#hwm = Number(h);
  }
  get highWaterMark(): number {
    return this.#hwm;
  }
  get size(): any {
    return __rs_count_size;
  }
  static {
    Object.defineProperty($COUNTQ.prototype, Symbol.toStringTag, { value: "CountQueuingStrategy", configurable: true });
  }
}
"#;

/// `ByteLengthQueuingStrategy`: a chunk's size is its `byteLength`.
pub(super) const BYTE_SRC: &str = r#"
const __rs_byte_size: any = (chunk: any): any => chunk.byteLength;
class $BYTEQ {
  #hwm: number;
  constructor(init: any) {
    if (init !== undefined && init !== null && typeof init !== "object" && typeof init !== "function") {
      throw new TypeError("Failed to construct 'ByteLengthQueuingStrategy': init must be an object");
    }
    const h: any = init === undefined || init === null ? undefined : init.highWaterMark;
    if (h === undefined) {
      throw new TypeError("Failed to construct 'ByteLengthQueuingStrategy': Missing required 'highWaterMark' property.");
    }
    this.#hwm = Number(h);
  }
  get highWaterMark(): number {
    return this.#hwm;
  }
  get size(): any {
    return __rs_byte_size;
  }
  static {
    Object.defineProperty($BYTEQ.prototype, Symbol.toStringTag, { value: "ByteLengthQueuingStrategy", configurable: true });
  }
}
"#;

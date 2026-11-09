//! The source of the built-in `events` module: Node's synchronous
//! `EventEmitter` (on / addListener / prependListener / once /
//! prependOnceListener / off / removeListener / removeAllListeners /
//! emit / listenerCount / listeners / rawListeners / eventNames /
//! setMaxListeners / getMaxListeners, the `newListener` and
//! `removeListener` events, `error` with no listener throwing), plus
//! `errorMonitor`, `getEventListeners` and `listenerCount`, written in
//! TypeScript and compiled with the program that imports it. The class
//! is the default export, as `require("events") === EventEmitter`.
//! Not provided: the promise and async-iterator helpers (`once`, `on`),
//! `EventTarget`, `captureRejections` and the leak warning.

pub(super) const SRC: &str = r#"export type Listener = (...args: any[]) => void;
export type EventName = string | symbol;

export const errorMonitor: symbol = Symbol("events.errorMonitor");

let __defaultMaxListeners = 10;

// how Node names a value inside an error message (a short `inspect`)
function __inspect(v: any, depth: number): string {
  if (typeof v === "string") {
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
  if (typeof v === "number") return Object.is(v, -0) ? "-0" : String(v);
  if (typeof v === "bigint") return String(v) + "n";
  if (typeof v === "symbol") return v.toString();
  if (typeof v === "function") {
    const name: string = v.name;
    return name.length > 0 ? "[Function: " + name + "]" : "[Function (anonymous)]";
  }
  if (v === null || typeof v !== "object") return String(v);
  if (Array.isArray(v)) {
    if (v.length === 0) return "[]";
    if (depth > 2) return "[Array]";
    const parts: string[] = [];
    for (const x of v) parts.push(__inspect(x, depth + 1));
    return "[ " + parts.join(", ") + " ]";
  }
  const keys = Object.keys(v);
  if (keys.length === 0) return "{}";
  if (depth > 2) return "[Object]";
  const parts: string[] = [];
  for (const k of keys) parts.push(k + ": " + __inspect(v[k], depth + 1));
  return "{ " + parts.join(", ") + " }";
}

// how Node describes the received value of a wrongly typed argument
function __received(v: any): string {
  if (v === null || v === undefined) return " Received " + String(v);
  if (typeof v === "function") return " Received function " + v.name;
  if (typeof v === "object") {
    // read in place: a constructor held in a binding stands every builtin
    // method call in the program down to the dynamic lane
    if (v.constructor !== undefined && v.constructor !== null && typeof v.constructor.name === "string")
      return " Received an instance of " + v.constructor.name;
    return " Received " + __inspect(v, 0);
  }
  let shown = __inspect(v, 0);
  if (shown.length > 28) shown = shown.slice(0, 25) + "...";
  return " Received type " + typeof v + " (" + shown + ")";
}

// Node's coded errors carry `code` and print as `Name [CODE]: message`
function __coded_text(err: any): string {
  return err.name + " [" + err.code + "]: " + err.message;
}

class __CodedError extends Error {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return __coded_text(this);
  }
}

class __CodedTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return __coded_text(this);
  }
}

class __CodedRangeError extends RangeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return __coded_text(this);
  }
}

function __check_listener(listener: any): void {
  if (typeof listener !== "function")
    throw new __CodedTypeError(
      'The "listener" argument must be of type function.' + __received(listener),
      "ERR_INVALID_ARG_TYPE",
    );
}

// the check setMaxListeners and the defaultMaxListeners setter share
function __check_max(n: any, what: string): void {
  if (typeof n !== "number")
    throw new __CodedTypeError(
      'The "' + what + '" argument must be of type number.' + __received(n),
      "ERR_INVALID_ARG_TYPE",
    );
  if (n < 0 || Number.isNaN(n))
    throw new __CodedRangeError(
      'The value of "' + what + '" is out of range. It must be >= 0. Received ' + __inspect(n, 0),
      "ERR_OUT_OF_RANGE",
    );
}

// the listener a registered entry stands for: a `once` wrapper answers
// the function it wraps
function __unwrap(l: Listener): Listener {
  const inner = (l as any).listener;
  return typeof inner === "function" ? inner : l;
}

function __once_wrap(target: EventEmitter, type: EventName, listener: Listener): Listener {
  let fired = false;
  const wrapped = function (...args: any[]): void {
    if (fired) return;
    target.removeListener(type, wrapped);
    fired = true;
    Reflect.apply(listener, target, args);
  };
  (wrapped as any).listener = listener;
  return wrapped;
}

// an array index spelled as a string sorts before every other key, as
// in an object's own-key order
function __array_index(k: string): boolean {
  if (k.length === 0 || k.length > 10) return false;
  if (k.length > 1 && k.charCodeAt(0) === 48) return false;
  for (let i = 0; i < k.length; i++) {
    const c = k.charCodeAt(i);
    if (c < 48 || c > 57) return false;
  }
  return Number(k) < 4294967295;
}

export class EventEmitter {
  // the statics are accessors over module state, so every binding of
  // the class (default, named, namespace member) reads and writes one value
  static get defaultMaxListeners(): number {
    return __defaultMaxListeners;
  }
  static set defaultMaxListeners(n: number) {
    __check_max(n, "defaultMaxListeners");
    __defaultMaxListeners = n;
  }
  static get errorMonitor(): symbol {
    return errorMonitor;
  }
  static get EventEmitter(): any {
    return EventEmitter;
  }

  private __events: Map<EventName, Listener[]> = new Map();
  private __maxListeners: number | undefined = undefined;

  static listenerCount(emitter: EventEmitter, type: EventName): number {
    return emitter.listenerCount(type);
  }

  private __add(type: EventName, listener: Listener, prepend: boolean): this {
    __check_listener(listener);
    if (this.__events.has("newListener")) this.emit("newListener", type, __unwrap(listener));
    const list = this.__events.get(type);
    if (list === undefined) this.__events.set(type, [listener]);
    else if (prepend) list.unshift(listener);
    else list.push(listener);
    return this;
  }

  on(type: EventName, listener: Listener): this {
    return this.__add(type, listener, false);
  }

  addListener(type: EventName, listener: Listener): this {
    return this.__add(type, listener, false);
  }

  prependListener(type: EventName, listener: Listener): this {
    return this.__add(type, listener, true);
  }

  // through `on`, so a subclass that overrides `on` sees the wrapper
  once(type: EventName, listener: Listener): this {
    __check_listener(listener);
    return this.on(type, __once_wrap(this, type, listener));
  }

  prependOnceListener(type: EventName, listener: Listener): this {
    __check_listener(listener);
    return this.__add(type, __once_wrap(this, type, listener), true);
  }

  removeListener(type: EventName, listener: Listener): this {
    __check_listener(listener);
    const list = this.__events.get(type);
    if (list === undefined) return this;
    for (let i = list.length - 1; i >= 0; i--) {
      const l = list[i];
      if (l === listener || (l as any).listener === listener) {
        if (list.length === 1) this.__events.delete(type);
        else list.splice(i, 1);
        if (this.__events.has("removeListener")) this.emit("removeListener", type, __unwrap(l));
        break;
      }
    }
    return this;
  }

  off(type: EventName, listener: Listener): this {
    return this.removeListener(type, listener);
  }

  removeAllListeners(type?: EventName): this {
    // no argument clears every event; an explicit undefined names the
    // event "undefined", as an object key would
    const all = arguments.length === 0;
    const key: EventName = type === undefined ? "undefined" : type;
    if (!this.__events.has("removeListener")) {
      if (all) this.__events = new Map();
      else this.__events.delete(key);
      return this;
    }
    if (all) {
      // in own-key order, as Node walks its events object
      for (const name of this.eventNames()) {
        if (name !== "removeListener") this.removeAllListeners(name);
      }
      this.removeAllListeners("removeListener");
      this.__events = new Map();
      return this;
    }
    const list = this.__events.get(key);
    if (list === undefined) return this;
    // the listeners leave last-added first, each announced as it goes
    for (let i = list.length - 1; i >= 0; i--) this.removeListener(key, list[i]);
    return this;
  }

  emit(type: EventName, ...args: any[]): boolean {
    if (type === "error" && this.__events.has(errorMonitor)) this.emit(errorMonitor, ...args);
    const list = this.__events.get(type);
    if (list === undefined) {
      if (type === "error") {
        const er = args.length > 0 ? args[0] : undefined;
        if (er instanceof Error) throw er;
        const err: any = new __CodedError("Unhandled error. (" + __inspect(er, 0) + ")", "ERR_UNHANDLED_ERROR");
        err.context = er;
        throw err;
      }
      return false;
    }
    // listeners added or removed while dispatching do not change this call
    const snapshot = list.slice();
    for (const l of snapshot) Reflect.apply(l, this, args);
    return true;
  }

  listenerCount(type: EventName, listener?: (...args: any[]) => void): number {
    const list = this.__events.get(type);
    if (list === undefined) return 0;
    if (listener == null) return list.length;
    let n = 0;
    for (const l of list) if (l === listener || (l as any).listener === listener) n++;
    return n;
  }

  listeners(type: EventName): Listener[] {
    const list = this.__events.get(type);
    if (list === undefined) return [];
    return list.map(__unwrap);
  }

  rawListeners(type: EventName): Listener[] {
    const list = this.__events.get(type);
    return list === undefined ? [] : list.slice();
  }

  eventNames(): EventName[] {
    const indices: string[] = [];
    const strings: string[] = [];
    const symbols: symbol[] = [];
    for (const k of this.__events.keys()) {
      // the cast restates the narrowing: a typed symbol[] push does not
      // see `typeof k === "symbol"` narrow the key union yet
      if (typeof k === "symbol") symbols.push(k as symbol);
      else if (__array_index(k)) indices.push(k);
      else strings.push(k);
    }
    indices.sort((a: string, b: string): number => Number(a) - Number(b));
    const out: EventName[] = [];
    for (const k of indices) out.push(k);
    for (const k of strings) out.push(k);
    for (const k of symbols) out.push(k);
    return out;
  }

  setMaxListeners(n: number): this {
    __check_max(n, "setMaxListeners");
    this.__maxListeners = n;
    return this;
  }

  getMaxListeners(): number {
    const n = this.__maxListeners;
    return n === undefined ? __defaultMaxListeners : n;
  }
}

export function getEventListeners(emitter: EventEmitter, type: EventName): Listener[] {
  return emitter.listeners(type);
}

export function listenerCount(emitter: EventEmitter, type: EventName): number {
  return emitter.listenerCount(type);
}

export default EventEmitter;
"#;

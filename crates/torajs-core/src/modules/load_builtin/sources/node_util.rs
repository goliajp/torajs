//! The source of the built-in `util` module, part one: `format`,
//! `formatWithOptions` and `inspect` (from the `internal/util/inspect`
//! module `assert` shares), `isDeepStrictEqual` (from
//! `internal/util/comparisons`), `promisify`, `callbackify`, `inherits`,
//! `deprecate`, `stripVTControlCharacters` and `types` (the `util/types`
//! module). Each is a named export of its own, so a program importing
//! one by name does not pull in the rest; the default export, an object
//! of them all, does.
//! `TextEncoder` / `TextDecoder` are the global classes, read through
//! the hidden bindings their injection gives a module.
//! Not provided: `debuglog`, `styleText`, `MIMEType` and the rest of
//! Node's `util`. A promisified or callbackified function and a deprecation
//! warning run their callback, settlement or warning as a microtask:
//! tr has no `process.nextTick` queue, and the warning is printed as
//! `[code] DeprecationWarning: message` without Node's process id.

pub(super) const SRC: &str = r#"import {
  CodedTypeError,
  formatWithOptionsInternal,
  inspect,
  inspectWith,
  received,
} from "node:internal/util/inspect";
import { deepEqual } from "node:internal/util/comparisons";
import * as types from "node:util/types";
export { inspect, types };
// the `util` module's functions

export function format(...args: any[]): string {
  return formatWithOptionsInternal(undefined, args);
}

export function formatWithOptions(inspectOptions: any, ...args: any[]): string {
  if (typeof inspectOptions !== "object" || inspectOptions === null)
    throw new CodedTypeError(
      'The "inspectOptions" argument must be of type object.' + received(inspectOptions),
      "ERR_INVALID_ARG_TYPE",
    );
  return formatWithOptionsInternal(inspectOptions, args);
}

export function isDeepStrictEqual(a: any, b: any): boolean {
  return deepEqual(a, b, true);
}

function __check_function(v: unknown, name: string): void {
  if (typeof v !== "function")
    throw new CodedTypeError('The "' + name + '" argument must be of type function.' + received(v), "ERR_INVALID_ARG_TYPE");
}

const __promisify_custom: symbol = Symbol.for("nodejs.util.promisify.custom");

// `to` takes over `from`'s own properties, its name and length among them
function __copy_own(to: any, from: any): void {
  for (const k of Object.getOwnPropertyNames(from)) {
    const d: any = Object.getOwnPropertyDescriptor(from, k);
    if (k === "prototype") continue;
    Object.defineProperty(to, k, d);
  }
  for (const s of Object.getOwnPropertySymbols(from)) Object.defineProperty(to, s, Object.getOwnPropertyDescriptor(from, s)!);
}

export function promisify(original: any): any {
  __check_function(original, "original");
  const own = original[__promisify_custom];
  if (own) {
    __check_function(own, "util.promisify.custom");
    Object.defineProperty(own, __promisify_custom, { value: own, enumerable: false, writable: false, configurable: true });
    return own;
  }
  const fn = function fn(this: any, ...args: any[]): Promise<any> {
    return new Promise((resolve: (v: any) => void, reject: (e: any) => void) => {
      args.push((err: any, ...values: any[]) => {
        if (err) return reject(err);
        resolve(values[0]);
      });
      Reflect.apply(original, this, args);
    });
  };
  Object.setPrototypeOf(fn, Object.getPrototypeOf(original));
  __copy_own(fn, original);
  Object.defineProperty(fn, __promisify_custom, { value: fn, enumerable: false, writable: false, configurable: true });
  return fn;
}
promisify.custom = __promisify_custom;

// Node's ERR_FALSY_VALUE_REJECTION: a promise rejected with a falsy
// value reaches the callback as an error carrying that value
class __FalsyRejection extends Error {
  code: string = "ERR_FALSY_VALUE_REJECTION";
  reason: unknown;
  constructor(reason: unknown) {
    super("Promise was rejected with falsy value");
    this.reason = reason;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

export function callbackify(original: any): any {
  __check_function(original, "original");
  function callbackified(this: any, ...args: any[]): void {
    const cb = args.pop();
    __check_function(cb, "last argument");
    const self = this;
    Reflect.apply(original, self, args).then(
      (ret: any) => queueMicrotask(() => cb.call(self, null, ret)),
      (rej: any) => queueMicrotask(() => cb.call(self, rej ? rej : new __FalsyRejection(rej))),
    );
  }
  __copy_own(callbackified, original);
  if (typeof original.length === "number")
    Object.defineProperty(callbackified, "length", { value: original.length + 1, configurable: true });
  if (typeof original.name === "string")
    Object.defineProperty(callbackified, "name", { value: original.name + "Callbackified", configurable: true });
  return callbackified;
}

export function inherits(ctor: any, superCtor: any): void {
  if (ctor === undefined || ctor === null)
    throw new CodedTypeError('The "ctor" argument must be of type function.' + received(ctor), "ERR_INVALID_ARG_TYPE");
  if (superCtor === undefined || superCtor === null)
    throw new CodedTypeError('The "superCtor" argument must be of type function.' + received(superCtor), "ERR_INVALID_ARG_TYPE");
  if (superCtor.prototype === undefined)
    throw new CodedTypeError(
      'The "superCtor.prototype" property must be of type object.' + received(superCtor.prototype),
      "ERR_INVALID_ARG_TYPE",
    );
  Object.defineProperty(ctor, "super_", { value: superCtor, writable: true, configurable: true });
  Object.setPrototypeOf(ctor.prototype, superCtor.prototype);
}

// the deprecation codes already warned about, so each warns once; made
// by the first deprecated call that warns
let __warned: Set<string> | null = null;

export function deprecate(fn: any, msg: string, code?: string): any {
  __check_function(fn, "fn");
  let warned = false;
  function deprecated(this: any, ...args: any[]): any {
    if (!warned) {
      warned = true;
      let seen = __warned;
      if (seen === null) {
        seen = new Set();
        __warned = seen;
      }
      if (code === undefined || !seen.has(code)) {
        if (code !== undefined) seen.add(code);
        const text = (code !== undefined ? "[" + code + "] " : "") + "DeprecationWarning: " + msg + "\n";
        queueMicrotask(() => process.stderr.write(text));
      }
    }
    if (new.target) return Reflect.construct(fn, args, new.target);
    return Reflect.apply(fn, this, args);
  }
  Object.setPrototypeOf(deprecated, fn);
  if (fn.prototype) deprecated.prototype = fn.prototype;
  return deprecated;
}

const __vt_re =
  /[\u001B\u009B][[\]()#;?]*(?:(?:(?:(?:;[-a-zA-Z\d\/\#&.:=?%@~_]+)*|[a-zA-Z\d]+(?:;[-a-zA-Z\d\/\#&.:=?%@~_]*)*)?(?:\u0007|\u001B\|\u009C))|(?:(?:\d{1,4}(?:;\d{0,4})*)?[\dA-PR-TZcf-ntqry=><~]))/g;

export function stripVTControlCharacters(str: string): string {
  if (typeof str !== "string")
    throw new CodedTypeError('The "str" argument must be of type string.' + received(str), "ERR_INVALID_ARG_TYPE");
  return str.replace(__vt_re, "");
}

// the global classes, under module names that leave the program's own
// reads of the global names alone
const __util_TextEncoder = __TextEncoder;
const __util_TextDecoder = __TextDecoder;
export { __util_TextDecoder as TextDecoder, __util_TextEncoder as TextEncoder };

// the default export: every function above, as Node's module object
const __util = {
  TextDecoder: __util_TextDecoder,
  TextEncoder: __util_TextEncoder,
  callbackify,
  deprecate,
  format,
  formatWithOptions,
  inherits,
  inspect,
  isDeepStrictEqual,
  parseArgs,
  promisify,
  stripVTControlCharacters,
  types,
};

export default __util;
"#;

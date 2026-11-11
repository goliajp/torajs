//! The source of the `util/types` module (also `util.types`): whether a
//! value is of a built-in kind, judged by its internal slots rather
//! than its prototype chain or toStringTag.

pub(super) const SRC: &str = r#"import { functionKind } from "node:internal/util/fn_kind";
// `util.types`: whether a value is of a built-in kind, judged by its
// internal slots (a prototype method that rejects any other receiver),
// not by its prototype chain or its toStringTag

function __brand(check: () => void): boolean {
  try {
    check();
    return true;
  } catch {
    return false;
  }
}

// the exported checks take `any`: a function declaration passed
// straight to an `unknown` parameter fails at run time with "function
// value has no function object"
function __is_obj(v: unknown): boolean {
  return (typeof v === "object" && v !== null) || typeof v === "function";
}

// the accessors the checks borrow, looked up when a check first runs:
// a program importing a check that borrows none never looks them up
let __looked_up = false;
let __typed_tag: any = undefined;
let __buffer_length: any = undefined;
// `undefined` where the host has no SharedArrayBuffer
let __shared_length: any = undefined;
function __look_up(): void {
  if (__looked_up) return;
  __typed_tag = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Uint8Array.prototype), Symbol.toStringTag);
  __buffer_length = Object.getOwnPropertyDescriptor(ArrayBuffer.prototype, "byteLength");
  const shared: any = (globalThis as any).SharedArrayBuffer;
  if (typeof shared === "function") __shared_length = Object.getOwnPropertyDescriptor(shared.prototype, "byteLength");
  // set last: a lookup that throws throws again on the next check
  __looked_up = true;
}

function __typed_kind(v: unknown): string | undefined {
  if (!__is_obj(v)) return undefined;
  __look_up();
  return __typed_tag.get.call(v);
}

export function isDate(v: any): boolean {
  return __is_obj(v) && __brand(() => Date.prototype.getTime.call(v));
}
export function isRegExp(v: any): boolean {
  // the `source` getter answers RegExp.prototype itself too (§22.2.6.13
  // step 3), which has no [[RegExpMatcher]]
  return (
    __is_obj(v) &&
    v !== RegExp.prototype &&
    __brand(() => Object.getOwnPropertyDescriptor(RegExp.prototype, "source")!.get!.call(v))
  );
}
export function isMap(v: any): boolean {
  return __is_obj(v) && __brand(() => Map.prototype.has.call(v, undefined));
}
export function isSet(v: any): boolean {
  return __is_obj(v) && __brand(() => Set.prototype.has.call(v, undefined));
}
export function isWeakMap(v: any): boolean {
  return __is_obj(v) && __brand(() => WeakMap.prototype.has.call(v, {}));
}
export function isWeakSet(v: any): boolean {
  return __is_obj(v) && __brand(() => WeakSet.prototype.has.call(v, {}));
}
// read off the value's header: a `then` probe would run a subclass's
// species constructor and mark a rejection handled
export function isPromise(v: any): boolean {
  return __torajs_is_promise(v);
}
export function isNativeError(v: any): boolean {
  return Error.isError(v);
}
export function isArrayBuffer(v: any): boolean {
  __look_up();
  return __is_obj(v) && __brand(() => __buffer_length.get.call(v));
}
export function isSharedArrayBuffer(v: any): boolean {
  __look_up();
  return __shared_length !== undefined && __is_obj(v) && __brand(() => __shared_length.get.call(v));
}
export function isAnyArrayBuffer(v: any): boolean {
  return isArrayBuffer(v) || isSharedArrayBuffer(v);
}
export function isArrayBufferView(v: any): boolean {
  return ArrayBuffer.isView(v);
}
export function isDataView(v: any): boolean {
  return ArrayBuffer.isView(v) && __typed_kind(v) === undefined;
}
export function isTypedArray(v: any): boolean {
  return __typed_kind(v) !== undefined;
}
export function isUint8Array(v: any): boolean {
  return __typed_kind(v) === "Uint8Array";
}
export function isUint8ClampedArray(v: any): boolean {
  return __typed_kind(v) === "Uint8ClampedArray";
}
export function isUint16Array(v: any): boolean {
  return __typed_kind(v) === "Uint16Array";
}
export function isUint32Array(v: any): boolean {
  return __typed_kind(v) === "Uint32Array";
}
export function isInt8Array(v: any): boolean {
  return __typed_kind(v) === "Int8Array";
}
export function isInt16Array(v: any): boolean {
  return __typed_kind(v) === "Int16Array";
}
export function isInt32Array(v: any): boolean {
  return __typed_kind(v) === "Int32Array";
}
export function isFloat32Array(v: any): boolean {
  return __typed_kind(v) === "Float32Array";
}
export function isFloat64Array(v: any): boolean {
  return __typed_kind(v) === "Float64Array";
}
export function isBigInt64Array(v: any): boolean {
  return __typed_kind(v) === "BigInt64Array";
}
export function isBigUint64Array(v: any): boolean {
  return __typed_kind(v) === "BigUint64Array";
}
export function isNumberObject(v: any): boolean {
  return __is_obj(v) && __brand(() => Number.prototype.valueOf.call(v));
}
export function isStringObject(v: any): boolean {
  return __is_obj(v) && __brand(() => String.prototype.valueOf.call(v));
}
export function isBooleanObject(v: any): boolean {
  return __is_obj(v) && __brand(() => Boolean.prototype.valueOf.call(v));
}
export function isBigIntObject(v: any): boolean {
  if (!__is_obj(v)) return false;
  try {
    return typeof BigInt.prototype.valueOf.call(v) === "bigint";
  } catch {
    return false;
  }
}
export function isSymbolObject(v: any): boolean {
  return __is_obj(v) && __brand(() => Symbol.prototype.valueOf.call(v));
}
export function isBoxedPrimitive(v: any): boolean {
  return isNumberObject(v) || isStringObject(v) || isBooleanObject(v) || isBigIntObject(v) || isSymbolObject(v);
}
export function isAsyncFunction(v: any): boolean {
  if (typeof v !== "function") return false;
  const kind = functionKind(v);
  return kind === "AsyncFunction" || kind === "AsyncGeneratorFunction";
}
export function isGeneratorFunction(v: any): boolean {
  if (typeof v !== "function") return false;
  const kind = functionKind(v);
  return kind === "GeneratorFunction" || kind === "AsyncGeneratorFunction";
}
// an iterator kind has no slot a method can test without advancing
// it: the object must inherit from the kind's prototype and carry its
// tag from there
function __iterator_of(v: unknown, proto: any, tag: string): boolean {
  return (
    __is_obj(v) &&
    proto.isPrototypeOf(v) &&
    !Object.prototype.hasOwnProperty.call(v, Symbol.toStringTag) &&
    Object.prototype.toString.call(v) === tag
  );
}
export function isGeneratorObject(v: any): boolean {
  const proto = Object.getPrototypeOf(Object.getPrototypeOf((function* () {})()));
  return __iterator_of(v, proto, "[object Generator]");
}
export function isMapIterator(v: any): boolean {
  return __iterator_of(v, Object.getPrototypeOf(new Map().entries()), "[object Map Iterator]");
}
export function isSetIterator(v: any): boolean {
  return __iterator_of(v, Object.getPrototypeOf(new Set().values()), "[object Set Iterator]");
}
"#;

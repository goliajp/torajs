//! The source of the `internal/util/comparisons` module, which `assert`
//! and `util.isDeepStrictEqual` import: Node's deep equality, loose
//! (`deepEqual`) and strict (`deepStrictEqual`), over primitives,
//! arrays, plain and class objects, boxed primitives, Map, Set, Date,
//! RegExp, Error, ArrayBuffer and its views, terminating on cyclic values.

pub(super) const SRC: &str = r#"
// Node's deep equality. Both modes first require the same
// Object.prototype.toString tag. Strict mode compares primitives with
// Object.is and objects with their prototypes and own enumerable string
// and symbol keys; loose mode compares primitives with == (NaN equal to
// NaN), ignores prototypes and symbol keys. A pair of objects already being compared further up
// answers equal, so cyclic values terminate.
class __Memo {
  a: any[] = [];
  b: any[] = [];
}

function __prim_equal(a: any, b: any, strictMode: boolean): boolean {
  if (strictMode) return Object.is(a, b);
  return a == b || (Number.isNaN(a) && Number.isNaN(b));
}

// own enumerable keys; strict mode adds the enumerable symbol keys
function __own_keys(v: any, strictMode: boolean): any[] {
  const keys: any[] = Object.keys(v);
  if (strictMode) {
    for (const s of Object.getOwnPropertySymbols(v)) {
      if (Object.prototype.propertyIsEnumerable.call(v, s)) keys.push(s);
    }
  }
  return keys;
}

function __keys_match(a: any, b: any, ka: any[], kb: any[], strictMode: boolean, memo: __Memo): boolean {
  if (ka.length !== kb.length) return false;
  for (const k of ka) {
    if (!Object.prototype.propertyIsEnumerable.call(b, k)) return false;
  }
  for (const k of ka) {
    if (!__deep(a[k], b[k], strictMode, memo)) return false;
  }
  return true;
}

function __keys_equal(a: any, b: any, strictMode: boolean, memo: __Memo): boolean {
  return __keys_match(a, b, __own_keys(a, strictMode), __own_keys(b, strictMode), strictMode, memo);
}

// the keys of an array or typed array that are not indices
function __named_keys(v: any, strictMode: boolean): any[] {
  return __own_keys(v, strictMode).filter((k: any) => typeof k !== "string" || !__index_key(k));
}

function __array_equal(a: any[], b: any[], strictMode: boolean, memo: __Memo): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (strictMode && i in a !== i in b) return false;
    if (!__deep(a[i], b[i], strictMode, memo)) return false;
  }
  return __keys_match(a, b, __named_keys(a, strictMode), __named_keys(b, strictMode), strictMode, memo);
}

function __index_key(k: string): boolean {
  if (k.length === 0) return false;
  for (let i = 0; i < k.length; i++) {
    const c = k.charCodeAt(i);
    if (c < 48 || c > 57) return false;
  }
  return k === "0" || k.charCodeAt(0) !== 48;
}

// a member of `b` deep-equal to `v`, not yet matched
function __take_match(v: any, rest: any[], strictMode: boolean, memo: __Memo): boolean {
  for (let i = 0; i < rest.length; i++) {
    if (__deep(v, rest[i], strictMode, memo)) {
      rest.splice(i, 1);
      return true;
    }
  }
  return false;
}

function __set_equal(a: Set<any>, b: Set<any>, strictMode: boolean, memo: __Memo): boolean {
  if (a.size !== b.size) return false;
  const pending: any[] = [];
  a.forEach((v: any) => {
    if (!b.has(v)) pending.push(v);
  });
  if (pending.length === 0) return true;
  const rest: any[] = [];
  b.forEach((v: any) => {
    if (!a.has(v)) rest.push(v);
  });
  for (const v of pending) {
    if (!__take_match(v, rest, strictMode, memo)) return false;
  }
  return true;
}

function __map_equal(a: Map<any, any>, b: Map<any, any>, strictMode: boolean, memo: __Memo): boolean {
  if (a.size !== b.size) return false;
  const pending: any[] = [];
  let same = true;
  a.forEach((v: any, k: any) => {
    if (!same) return;
    if (b.has(k)) {
      if (!__deep(v, b.get(k), strictMode, memo)) same = false;
    } else {
      pending.push([k, v]);
    }
  });
  if (!same) return false;
  if (pending.length === 0) return true;
  const rest: any[] = [];
  b.forEach((v: any, k: any) => {
    if (!a.has(k)) rest.push([k, v]);
  });
  for (const entry of pending) {
    if (!__take_match(entry, rest, strictMode, memo)) return false;
  }
  return true;
}

// the bytes a buffer or view covers
function __bytes(v: any): Uint8Array {
  if (ArrayBuffer.isView(v)) return new Uint8Array(v.buffer, v.byteOffset, v.byteLength);
  return new Uint8Array(v);
}

function __bytes_equal(a: any, b: any): boolean {
  const x = __bytes(a);
  const y = __bytes(b);
  if (x.length !== y.length) return false;
  for (let i = 0; i < x.length; i++) {
    if (x[i] !== y[i]) return false;
  }
  return true;
}

// loose mode compares float elements with !==, so 0 equals -0
function __float_elements_equal(a: any, b: any): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

// an own `cause` or `errors`, enumerable or not, on both or neither
function __error_field_equal(a: any, b: any, key: string, strictMode: boolean, memo: __Memo): boolean {
  const has = Object.prototype.hasOwnProperty.call(a, key);
  if (has !== Object.prototype.hasOwnProperty.call(b, key)) return false;
  return !has || __deep(a[key], b[key], strictMode, memo);
}

function __error_equal(a: any, b: any, strictMode: boolean, memo: __Memo): boolean {
  if (a.message !== b.message || a.name !== b.name) return false;
  return __error_field_equal(a, b, "cause", strictMode, memo) && __error_field_equal(a, b, "errors", strictMode, memo);
}

const __boxed_tags: string[] = [
  "[object Number]",
  "[object String]",
  "[object Boolean]",
  "[object BigInt]",
  "[object Symbol]",
];

function __object_equal(a: any, b: any, strictMode: boolean, memo: __Memo): boolean {
  const tag = Object.prototype.toString.call(a);
  if (tag !== Object.prototype.toString.call(b)) return false;
  if (strictMode && Object.getPrototypeOf(a) !== Object.getPrototypeOf(b)) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  if (Array.isArray(a)) return __array_equal(a, b, strictMode, memo);
  if (ArrayBuffer.isView(a) || ArrayBuffer.isView(b)) {
    if (!(ArrayBuffer.isView(a) && ArrayBuffer.isView(b))) return false;
    const floats = tag === "[object Float32Array]" || tag === "[object Float64Array]";
    const same = !strictMode && floats ? __float_elements_equal(a, b) : __bytes_equal(a, b);
    if (!same) return false;
    return __keys_match(a, b, __named_keys(a, strictMode), __named_keys(b, strictMode), strictMode, memo);
  }
  if (tag === "[object ArrayBuffer]" || tag === "[object SharedArrayBuffer]") {
    if (!__bytes_equal(a, b)) return false;
  } else if (__boxed_tags.includes(tag)) {
    if (!Object.is(a.valueOf(), b.valueOf())) return false;
  } else if (a instanceof Date || b instanceof Date) {
    if (!(a instanceof Date && b instanceof Date)) return false;
    if (!Object.is(a.getTime(), b.getTime())) return false;
  } else if (a instanceof RegExp || b instanceof RegExp) {
    if (!(a instanceof RegExp && b instanceof RegExp)) return false;
    if (a.source !== b.source || a.flags !== b.flags || a.lastIndex !== b.lastIndex) return false;
  } else if (a instanceof Error || b instanceof Error) {
    if (!(a instanceof Error && b instanceof Error)) return false;
    if (!__error_equal(a, b, strictMode, memo)) return false;
  } else if (a instanceof Map || b instanceof Map) {
    if (!(a instanceof Map && b instanceof Map)) return false;
    if (!__map_equal(a, b, strictMode, memo)) return false;
  } else if (a instanceof Set || b instanceof Set) {
    if (!(a instanceof Set && b instanceof Set)) return false;
    if (!__set_equal(a, b, strictMode, memo)) return false;
  }
  return __keys_equal(a, b, strictMode, memo);
}

function __deep(a: any, b: any, strictMode: boolean, memo: __Memo): boolean {
  if (a === b) return !strictMode || Object.is(a, b);
  const ao = (typeof a === "object" && a !== null) || typeof a === "function";
  const bo = (typeof b === "object" && b !== null) || typeof b === "function";
  if (!ao || !bo) return !ao && !bo && __prim_equal(a, b, strictMode);
  if (typeof a === "function" || typeof b === "function") return false;
  let ia = -1;
  let ib = -1;
  for (let i = 0; i < memo.a.length; i++) {
    if (memo.a[i] === a && memo.b[i] === b) return true;
    if (ia < 0 && memo.a[i] === a) ia = i;
    if (ib < 0 && memo.b[i] === b) ib = i;
  }
  if (ia >= 0 && ib >= 0) return ia === ib;
  memo.a.push(a);
  memo.b.push(b);
  const eq = __object_equal(a, b, strictMode, memo);
  memo.a.pop();
  memo.b.pop();
  return eq;
}

export function deepEqual(a: unknown, b: unknown, strictMode: boolean): boolean {
  return __deep(a, b, strictMode, new __Memo());
}
"#;

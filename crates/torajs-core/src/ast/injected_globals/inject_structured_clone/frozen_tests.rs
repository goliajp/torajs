//! The walk's source as plain text, from before it became a template,
//! and the composition `inject` made of it then: every program that
//! injects the walk must get the same text, so its output stays
//! byte-identical.

use super::super::inject_blob;
use super::source;
use crate::ast::Ast;
use crate::{lexer, parser};

fn frozen(
    platform: &[&str],
    copy: &str,
    public: bool,
    regexp: bool,
    string_object: bool,
) -> String {
    let tests: String = platform
        .iter()
        .map(|c| format!(" ||\n    v instanceof {c}"))
        .collect();
    [
        (SRC.replace("$PLATFORM", &tests))
            .replace("$COPY", copy)
            .as_str(),
        if public { PUBLIC } else { "" },
        if regexp { REGEXP } else { REGEXP_NONE },
        if string_object {
            STRING_OBJECT
        } else {
            STRING_OBJECT_NONE
        },
    ]
    .concat()
}

/// The line the Blob injection hands the walk for `program`.
fn copy_line(program: &str) -> String {
    let tokens = lexer::tokenize(program).expect("lexes");
    let mut ast: Ast = parser::parse(program, &tokens).expect("parses");
    inject_blob::inject(&mut ast, true).expect("injects a blob")
}

#[test]
fn every_composition_matches_the_text_before_the_template() {
    let copies = [
        String::new(),
        copy_line("new Blob([]);\n"),
        copy_line("new File([], \"a\");\n"),
        copy_line("class Blob {}\nnew File([], \"a\");\n"),
    ];
    assert!(copies[1].contains("instanceof Blob)"), "{}", copies[1]);
    assert_ne!(copies[3], copies[2]);
    let platforms: [&[&str]; 3] = [
        &[],
        &["Headers"],
        &["AbortController", "Event", "EventTarget"],
    ];
    let mut n = 0;
    for platform in platforms {
        for copy in &copies {
            for bits in 0..8 {
                let (public, regexp, string_object) = (bits & 1 != 0, bits & 2 != 0, bits & 4 != 0);
                let now = source(platform, copy, public, regexp, string_object);
                let then = frozen(platform, copy, public, regexp, string_object);
                assert!(
                    now == then,
                    "{platform:?} {copy:?} public={public} regexp={regexp} \
                     string_object={string_object}"
                );
                assert!(!now.contains('%'));
                n += 1;
            }
        }
    }
    assert_eq!(n, 96);
}

const SRC: &str = r#"
function __sc_fail(): any {
  throw __DOMException_new("The object can not be cloned.", "DataCloneError");
}

function __sc_is_object(v: any): boolean {
  return (typeof v === "object" && v !== null) || typeof v === "function";
}

function __sc_index_key(k: string): boolean {
  if (k.length === 0) return false;
  for (let i = 0; i < k.length; i++) {
    const c = k.charCodeAt(i);
    if (c < 48 || c > 57) return false;
  }
  return k === "0" || k.charCodeAt(0) !== 48;
}

// a data property, as CreateDataProperty makes one: assigning
// "__proto__" would set the copy's prototype instead
function __sc_put(out: any, k: string, x: any): void {
  if (k === "__proto__") {
    Object.defineProperty(out, k, { value: x, writable: true, enumerable: true, configurable: true });
  } else {
    out[k] = x;
  }
}

// copied through a view: ArrayBuffer.prototype.slice links the
// dynamic runtime's generic slice
function __sc_bytes(from: any, to: any): void {
  new Uint8Array(to).set(new Uint8Array(from));
}

// an empty buffer as long as `b`, resizable up to the same maximum when `b` is
function __sc_new_buffer(b: any): any {
  if (b.resizable) return new ArrayBuffer(b.byteLength, { maxByteLength: b.maxByteLength });
  return new ArrayBuffer(b.byteLength);
}

function __sc_buffer(b: any, memo: Map<any, any>): any {
  if (memo.has(b)) return memo.get(b);
  if (b.detached) return __sc_fail();
  const out = __sc_new_buffer(b);
  __sc_bytes(b, out);
  memo.set(b, out);
  return out;
}

function __sc_view(v: any, memo: Map<any, any>): any {
  // 1: the length tracks the buffer, 0: fixed, -1: out of bounds or detached
  const extent: number = __torajs_view_extent(v);
  if (extent < 0) return __sc_fail();
  const b: any = __sc_buffer(v.buffer, memo);
  const off: number = v.byteOffset;
  if (v instanceof DataView) return extent === 1 ? new DataView(b, off) : new DataView(b, off, v.byteLength);
  // an undefined length makes a view over a resizable buffer track it
  const n: any = extent === 1 ? undefined : v.length;
  if (v instanceof Uint8Array) return new Uint8Array(b, off, n);
  if (v instanceof Int8Array) return new Int8Array(b, off, n);
  if (v instanceof Uint8ClampedArray) return new Uint8ClampedArray(b, off, n);
  if (v instanceof Int16Array) return new Int16Array(b, off, n);
  if (v instanceof Uint16Array) return new Uint16Array(b, off, n);
  if (v instanceof Int32Array) return new Int32Array(b, off, n);
  if (v instanceof Uint32Array) return new Uint32Array(b, off, n);
  if (v instanceof Float32Array) return new Float32Array(b, off, n);
  if (v instanceof Float64Array) return new Float64Array(b, off, n);
  if (v instanceof Float16Array) return new Float16Array(b, off, n);
  if (v instanceof BigInt64Array) return new BigInt64Array(b, off, n);
  if (v instanceof BigUint64Array) return new BigUint64Array(b, off, n);
  return __sc_fail();
}

// a native error of `name`, with `m` as its message unless undefined
function __sc_error_of(name: string, m: any): any {
  if (name === "EvalError") return m === undefined ? new EvalError() : new EvalError(m);
  if (name === "RangeError") return m === undefined ? new RangeError() : new RangeError(m);
  if (name === "ReferenceError") return m === undefined ? new ReferenceError() : new ReferenceError(m);
  if (name === "SyntaxError") return m === undefined ? new SyntaxError() : new SyntaxError(m);
  if (name === "TypeError") return m === undefined ? new TypeError() : new TypeError(m);
  if (name === "URIError") return m === undefined ? new URIError() : new URIError(m);
  return m === undefined ? new Error() : new Error(m);
}

// the message an own data property gives, or undefined
function __sc_message(v: any): any {
  const d: any = Object.getOwnPropertyDescriptor(v, "message");
  return d !== undefined && "value" in d ? String(d.value) : undefined;
}

function __sc_error(v: any): any {
  const name: any = v.name;
  const m: any = __sc_message(v);
  if (__DOMException_is(v)) return __DOMException_new(m === undefined ? "" : m, String(name));
  const out: any = __sc_error_of(typeof name === "string" ? name : "Error", m);
  const stack: any = v.stack;
  if (typeof stack === "string") out.stack = stack;
  return out;
}

// a Boolean, Number, String or BigInt object, or undefined for any other.
// The clone holds the cell's [[NumberData]] / [[BooleanData]]:
// `Number(v)` or `v == true` would run an own or patched `valueOf`,
// and a builtin method called through `call` links the String exotic
// object (about 0.6 MB) into every clone
function __sc_boxed(v: any): any {
  if (v instanceof Number) return new Number(__torajs_number_data(v));
  if (v instanceof Boolean) return new Boolean(__torajs_boolean_data(v) === 1);
  if (v instanceof String) return __sc_string_object(v);
  // `Object(1n)` answers the primitive here, so no BigInt object
  // reaches this
  if (v instanceof BigInt) return __sc_fail();
  return undefined;
}

function __sc_fill_array(v: any, out: any, memo: Map<any, any>): any {
  const n: number = v.length;
  for (let i = 0; i < n; i++) {
    if (i in v) out[i] = __sc_value(v[i], memo);
  }
  for (const k of Object.keys(v)) {
    if (!__sc_index_key(k)) __sc_put(out, k, __sc_value(v[k], memo));
  }
  return out;
}

function __sc_fill_keys(v: any, out: any, memo: Map<any, any>): any {
  for (const k of Object.keys(v)) __sc_put(out, k, __sc_value(v[k], memo));
  return out;
}

function __sc_collection(v: any, memo: Map<any, any>): any {
  if (v instanceof Map) {
    const m = new Map<any, any>();
    memo.set(v, m);
    const entries: any[] = [];
    v.forEach((x: any, k: any) => {
      entries.push(k);
      entries.push(x);
    });
    for (let i = 0; i < entries.length; i += 2) {
      m.set(__sc_value(entries[i], memo), __sc_value(entries[i + 1], memo));
    }
    return m;
  }
  const s = new Set<any>();
  memo.set(v, s);
  const members: any[] = [];
  v.forEach((x: any) => {
    members.push(x);
  });
  for (const x of members) s.add(__sc_value(x, memo));
  return s;
}

// an object with internal slots the walk does not copy
function __sc_opaque(v: any): boolean {
  return (
    v instanceof Promise ||
    v instanceof WeakMap ||
    v instanceof WeakSet ||
    v instanceof WeakRef ||
    v instanceof FinalizationRegistry ||
    v instanceof Symbol$PLATFORM
  );
}

function __sc_object(v: any, memo: Map<any, any>): any {
  if (Array.isArray(v)) {
    const out: any = new Array(v.length);
    memo.set(v, out);
    return __sc_fill_array(v, out, memo);
  }
  if (v instanceof Map || v instanceof Set) return __sc_collection(v, memo);
  if (v instanceof ArrayBuffer) return __sc_buffer(v, memo);
  let out: any = __sc_boxed(v);
  if (out === undefined) {
    if (ArrayBuffer.isView(v)) out = __sc_view(v, memo);
    // the Date constructor reads a Date argument's time value, not its getTime
    else if (v instanceof Date) out = new Date(v);
    else if (v instanceof RegExp) out = __sc_regexp(v);
    else if (v instanceof Error) out = __sc_error(v);$COPY
    else if (__sc_opaque(v)) return __sc_fail();
    else {
      out = {};
      memo.set(v, out);
      return __sc_fill_keys(v, out, memo);
    }
  }
  memo.set(v, out);
  return out;
}

function __sc_value(v: any, memo: Map<any, any>): any {
  const t = typeof v;
  if (t === "symbol" || t === "function") return __sc_fail();
  if (t !== "object" || v === null) return v;
  if (memo.has(v)) return memo.get(v);
  return __sc_object(v, memo);
}

// the ArrayBuffers `options.transfer` lists, each already given its copy in `memo`
function __sc_transfer_list(options: any, memo: Map<any, any>): any[] {
  const moved: any[] = [];
  if (options === undefined || options === null) return moved;
  if (!__sc_is_object(options)) throw new TypeError("structuredClone: options is not an object");
  const list: any = options.transfer;
  if (list === undefined) return moved;
  if (!__sc_is_object(list)) throw new TypeError("structuredClone: transfer is not a sequence");
  for (const b of list) {
    if (!__sc_is_object(b)) throw new TypeError("structuredClone: a transfer entry is not an object");
    moved.push(b);
  }
  for (const b of moved) {
    if (!(b instanceof ArrayBuffer)) return __sc_fail();
    if (memo.has(b) || b.detached || b.immutable) return __sc_fail();
    memo.set(b, __sc_new_buffer(b));
  }
  return moved;
}

function __sc_clone(value: any, options: any, n: number): any {
  if (n < 1) throw new TypeError("structuredClone: 1 argument required, but only 0 present");
  if (options === undefined && !__sc_is_object(value)) {
    return typeof value === "symbol" ? __sc_fail() : value;
  }
  const memo = new Map<any, any>();
  const moved: any[] = __sc_transfer_list(options, memo);
  const out: any = __sc_value(value, memo);
  for (const b of moved) {
    __sc_bytes(b, memo.get(b));
    b.transfer();
  }
  return out;
}
"#;

/// The function itself, for a program that reads it; an injected
/// `MessagePort` copies through the walk alone.
const PUBLIC: &str = r#"
function structuredClone<__ScT, __ScO>(value: __ScT, options: __ScO): __ScT {
  return __sc_clone(value, options, arguments.length) as __ScT;
}
"#;

const REGEXP: &str = r#"
function __sc_regexp(v: any): any {
  return new RegExp(v.source, v.flags);
}
"#;

const REGEXP_NONE: &str = r#"
function __sc_regexp(v: any): any {
  return __sc_fail();
}
"#;

const STRING_OBJECT: &str = r#"
function __sc_string_object(v: any): any {
  return new String(String.prototype.valueOf.call(v));
}
"#;

const STRING_OBJECT_NONE: &str = r#"
function __sc_string_object(v: any): any {
  return __sc_fail();
}
"#;

//! The TypeScript the program gets for `Blob` and `File` (File API
//! §3, §4); [`super::inject_blob`] decides which names each class is
//! declared as. `$Blob` is the `Blob` class, `$File` the `File` class.
//!
//! A blob's byte sequence is a `Uint8Array` no one writes after the
//! constructor: `slice` answers a view over the same bytes, `bytes()`
//! and `arrayBuffer()` answer copies. The constructors convert their
//! arguments as WebIDL does, in argument order (the parts, the name,
//! then the dictionary members in lexicographic order, the inherited
//! dictionary's first), and process the parts after the conversion,
//! so a buffer is read when the bytes are put together.
//!
//! The bytes a constructor takes without converting anything (a
//! `slice`, a `File`'s own construction, a structured clone) are put in
//! `__Blob_next` just before it runs; no program code runs between
//! the two. The bytes of a value that may be a blob are read through
//! `__Blob_bytes`, the closure the class's static block makes, since a
//! private name is in scope only in the class body.
//!
//! `stream()` is not there: nothing else gives the program a
//! `ReadableStream`.

/// The helpers and the `Blob` class.
pub(super) const BLOB_SRC: &str = r#"
let __Blob_next: Uint8Array | null = null;
let __Blob_nextType: string = "";
// a blob's bytes, or null for a value that is not a blob
let __Blob_bytes: (v: any) => Uint8Array | null = (v: any): Uint8Array | null => null;

function __Blob_is_object(v: any): boolean {
  return (typeof v === "object" && v !== null) || typeof v === "function";
}

// the type a constructor or slice keeps: empty when a character is
// outside U+0020 to U+007E, else lowercased
function __Blob_type(t: string): string {
  for (let i = 0; i < t.length; i++) {
    const c = t.charCodeAt(i);
    if (c < 32 || c > 126) {
      return "";
    }
  }
  return t.toLowerCase();
}

// convert line endings to native (§3.1.1): LF, on every host tr targets
function __Blob_native(s: string): string {
  let out = "";
  let from = 0;
  for (let i = 0; i < s.length; i++) {
    if (s.charCodeAt(i) === 13) {
      out += s.slice(from, i) + "\n";
      if (i + 1 < s.length && s.charCodeAt(i + 1) === 10) {
        i++;
      }
      from = i + 1;
    }
  }
  return from === 0 && out.length === 0 ? s : out + s.slice(from);
}

// the parts of a sequence<BlobPart>: each a blob's bytes, an
// ArrayBuffer, a view, or the USVString of anything else
function __Blob_parts(parts: any, what: string): any[] {
  const out: any[] = [];
  if (parts === undefined) {
    return out;
  }
  if (!__Blob_is_object(parts) || typeof parts[Symbol.iterator] !== "function") {
    throw new TypeError("Failed to construct '" + what + "': The provided value cannot be converted to a sequence.");
  }
  for (const v of parts) {
    const bytes = __Blob_is_object(v) ? __Blob_bytes(v) : null;
    if (bytes !== null) {
      out.push(bytes);
    } else if (v instanceof ArrayBuffer || ArrayBuffer.isView(v)) {
      out.push(v);
    } else {
      out.push(`${v}`);
    }
  }
  return out;
}

// the copy of the bytes a buffer source holds; a detached buffer holds none
function __Blob_view(p: any): Uint8Array {
  if (p instanceof ArrayBuffer) {
    return p.detached ? new Uint8Array(0) : new Uint8Array(p);
  }
  if (p.buffer.detached) {
    return new Uint8Array(0);
  }
  return new Uint8Array(p.buffer, p.byteOffset, p.byteLength);
}

// process blob parts (§3.1.1)
function __Blob_join(list: any[], native: boolean): Uint8Array {
  const chunks: Uint8Array[] = [];
  let n = 0;
  for (let i = 0; i < list.length; i++) {
    const p: any = list[i];
    let c: Uint8Array;
    if (typeof p === "string") {
      c = __torajs_text_encode(native ? __Blob_native(p) : p);
    } else {
      c = __Blob_view(p);
    }
    chunks.push(c);
    n += c.length;
  }
  const out = new Uint8Array(n);
  let at = 0;
  for (let i = 0; i < chunks.length; i++) {
    out.set(chunks[i], at);
    at += chunks[i].length;
  }
  return out;
}

// a dictionary argument: undefined and null are an empty one
function __Blob_dict(options: any, what: string): boolean {
  if (options === undefined || options === null) {
    return false;
  }
  if (!__Blob_is_object(options)) {
    throw new TypeError("Failed to construct '" + what + "': The provided value is not of type '" + what + "PropertyBag'.");
  }
  return true;
}

// the `endings` member: whether it is "native"
function __Blob_endings(options: any): boolean {
  const v: any = options.endings;
  if (v === undefined) {
    return false;
  }
  const s = `${v}`;
  if (s !== "native" && s !== "transparent") {
    throw new TypeError("The provided value '" + s + "' is not a valid enum value of type EndingType.");
  }
  return s === "native";
}

// the `type` member as the constructor keeps it
function __Blob_bag_type(options: any): string {
  const v: any = options.type;
  return v === undefined ? "" : __Blob_type(`${v}`);
}

// [Clamp] long long (WebIDL §3.2.4.9): NaN is 0, the value is clamped
// to the 53-bit range and rounded to the nearest integer, ties to even
function __Blob_clamp(v: any): number {
  const x: number = +v;
  if (x !== x) {
    return 0;
  }
  const y = Math.min(Math.max(x, -9007199254740991), 9007199254740991);
  const f = Math.floor(y);
  const d = y - f;
  const r = d > 0.5 || (d === 0.5 && f % 2 !== 0) ? f + 1 : f;
  return r === 0 ? 0 : r;
}

// a relative index of `slice` (§3.3.1)
function __Blob_index(v: any, size: number): number {
  const x = __Blob_clamp(v);
  return x < 0 ? Math.max(size + x, 0) : Math.min(x, size);
}

// the printer (torajs-blob-rt) reads the first two fields, and a
// file's next two
class $Blob {
  #type: string;
  #bytes: Uint8Array;
  constructor(blobParts: any = undefined, options: any = undefined) {
    const next = __Blob_next;
    if (next !== null) {
      __Blob_next = null;
      this.#bytes = next;
      this.#type = __Blob_nextType;
    } else {
      const list = __Blob_parts(blobParts, "Blob");
      const has = __Blob_dict(options, "Blob");
      const native = has && __Blob_endings(options);
      this.#type = has ? __Blob_bag_type(options) : "";
      this.#bytes = __Blob_join(list, native);
    }
  }
  get size(): number {
    return this.#bytes.length;
  }
  get type(): string {
    return this.#type;
  }
  slice(start: any = undefined, end: any = undefined, contentType: any = undefined): $Blob {
    const size = this.#bytes.length;
    const from = start === undefined ? 0 : __Blob_index(start, size);
    const to = end === undefined ? size : __Blob_index(end, size);
    const type = contentType === undefined ? "" : __Blob_type(`${contentType}`);
    __Blob_next = this.#bytes.subarray(from, Math.max(to, from));
    __Blob_nextType = type;
    return new $Blob();
  }
  async text(): Promise<string> {
    return __torajs_text_decode(this.#bytes, new Uint8Array(6), 0);
  }
  async arrayBuffer(): Promise<ArrayBuffer> {
    const b = new ArrayBuffer(this.#bytes.length);
    new Uint8Array(b).set(this.#bytes);
    return b;
  }
  async bytes(): Promise<Uint8Array> {
    return new Uint8Array(this.#bytes);
  }
  static {
    __Blob_bytes = (v: any): Uint8Array | null => (#bytes in v ? v.#bytes : null);
$BLOB_CLONE    for (const n of ["size", "type", "slice", "text", "arrayBuffer", "bytes"]) {
      Object.defineProperty($Blob.prototype, n, { enumerable: true });
    }
    Object.defineProperty($Blob.prototype, Symbol.toStringTag, {
      value: "Blob",
      configurable: true,
    });
  }
}
__torajs_blob_inspect_install("$Blob", 0);
"#;

/// The `File` class.
pub(super) const FILE_SRC: &str = r#"
let __File_nextName: string = "";
let __File_nextModified: number = 0;

// long long (WebIDL §3.2.4.9): NaN and the infinities are 0, the
// value is truncated and wrapped into the signed 64-bit range
function __File_long_long(v: any): number {
  const x: number = +v;
  if (x !== x || x === Infinity || x === -Infinity) {
    return 0;
  }
  let y = Math.trunc(x) % 18446744073709551616;
  if (y >= 9223372036854775808) {
    y -= 18446744073709551616;
  } else if (y < -9223372036854775808) {
    y += 18446744073709551616;
  }
  return y === 0 ? 0 : y;
}

class $File extends $Blob {
  #name: string;
  #lastModified: number;
  constructor(fileBits: any, fileName: any, options: any = undefined) {
    if (__Blob_next === null) {
      const n = arguments.length;
      if (n < 2) {
        throw new TypeError("Failed to construct 'File': 2 arguments required, but only " + n + " present.");
      }
      const list = __Blob_parts(fileBits, "File");
      const name = `${fileName}`.toWellFormed();
      const has = __Blob_dict(options, "File");
      const native = has && __Blob_endings(options);
      const type = has ? __Blob_bag_type(options) : "";
      const modified: any = has ? options.lastModified : undefined;
      __File_nextModified = modified === undefined ? Date.now() : __File_long_long(modified);
      __File_nextName = name;
      __Blob_nextType = type;
      __Blob_next = __Blob_join(list, native);
    }
    super();
    this.#name = __File_nextName;
    this.#lastModified = __File_nextModified;
  }
  get name(): string {
    return this.#name;
  }
  get lastModified(): number {
    return this.#lastModified;
  }
  static {
$FILE_CLONE    for (const n of ["name", "lastModified"]) {
      Object.defineProperty($File.prototype, n, { enumerable: true });
    }
    Object.defineProperty($File.prototype, Symbol.toStringTag, {
      value: "File",
      configurable: true,
    });
  }
}
__torajs_blob_inspect_install("$File", 1);
"#;

/// What the static block of `Blob` adds for a program that clones.
pub(super) const BLOB_CLONE: &str = "    __Blob_typeOf = (v: any): string => v.#type;\n";

/// What the static block of `File` adds for a program that clones.
pub(super) const FILE_CLONE: &str = r#"    __File_of = (v: any): boolean => {
      if (!(#name in v)) {
        return false;
      }
      __File_nextName = v.#name;
      __File_nextModified = v.#lastModified;
      return true;
    };
"#;

/// The structured clone of a blob (HTML §2.7.3 with File API §3.4,
/// §4.3): a new blob over the same bytes, a file with the same name and
/// modification time too. Goes in front of the classes.
pub(super) const CLONE_HEAD: &str = r#"
let __Blob_typeOf: (v: any) => string = (v: any): string => "";
"#;

/// [`CLONE_HEAD`]'s part for a program with `File`.
pub(super) const CLONE_FILE_HEAD: &str = r#"
let __File_of: (v: any) => boolean = (v: any): boolean => false;
"#;

/// The clone function for a program with `File` (`$CLONE_FILE` is
/// the test) or without it.
pub(super) const CLONE_FN: &str = r#"
function __Blob_clone(v: any): any {
  __Blob_nextType = __Blob_typeOf(v);
  __Blob_next = __Blob_bytes(v);
  $CLONE_FILE
  return new $Blob();
}
"#;

/// The line of [`CLONE_FN`] that clones a file.
pub(super) const CLONE_FILE_LINE: &str =
    "if (__File_of(v)) return new $File(undefined, undefined);";

//! The `internal/buffer` module's source: the part of Node's `Buffer`
//! the built-in modules hand out (`child_process` output, `http`
//! bodies), a `Uint8Array` whose `toString(encoding)` decodes it, and
//! the Latin-1 spelling of bytes the kernels take and give. UTF-8 is
//! decoded by the child_process kernel, the one decoder both modules
//! link, with Node's replacement of each ill-formed sequence by U+FFFD
//! and a byte order mark kept as text; `TextDecoder` would link a
//! second one.

pub(super) const SRC: &str = r#"export class Buffer extends Uint8Array {
  toString(encoding?: string): string {
    const enc = encoding === undefined ? "utf8" : String(encoding);
    const lower = enc.toLowerCase();
    if (lower === "utf8" || lower === "utf-8") return __torajs_cp_utf8(latin1Of(this));
    return decodeLatin1(latin1Of(this), enc);
  }
}

// the bytes as a string of as many code units
export function latin1Of(bytes: Uint8Array): string {
  const parts: string[] = [];
  for (let i = 0; i < bytes.length; i++) parts.push(String.fromCharCode(bytes[i]));
  return parts.join("");
}

// the bytes a Latin-1 string spells
export function bufferOf(raw: string): Buffer {
  const out = new Buffer(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw.charCodeAt(i);
  return out;
}

const __HEX = "0123456789abcdef";
const __BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// the bytes `raw` spells, decoded as Node's `buf.toString(encoding)`
// for every encoding but UTF-8
export function decodeLatin1(raw: string, encoding: string): string {
  const enc = encoding.toLowerCase();
  if (enc === "latin1" || enc === "binary") return raw;
  const parts: string[] = [];
  if (enc === "ascii") {
    for (let i = 0; i < raw.length; i++) parts.push(String.fromCharCode(raw.charCodeAt(i) & 0x7f));
  } else if (enc === "hex") {
    for (let i = 0; i < raw.length; i++) {
      const b = raw.charCodeAt(i);
      parts.push(__HEX[b >> 4] + __HEX[b & 15]);
    }
  } else if (enc === "ucs2" || enc === "ucs-2" || enc === "utf16le" || enc === "utf-16le") {
    for (let i = 0; i + 1 < raw.length; i += 2) {
      parts.push(String.fromCharCode(raw.charCodeAt(i) | (raw.charCodeAt(i + 1) << 8)));
    }
  } else if (enc === "base64" || enc === "base64url") {
    const url = enc === "base64url";
    const table = url ? __BASE64.slice(0, 62) + "-_" : __BASE64;
    for (let i = 0; i < raw.length; i += 3) {
      const n = raw.length - i;
      const b0 = raw.charCodeAt(i);
      const b1 = n > 1 ? raw.charCodeAt(i + 1) : 0;
      const b2 = n > 2 ? raw.charCodeAt(i + 2) : 0;
      parts.push(table[b0 >> 2] + table[((b0 & 3) << 4) | (b1 >> 4)]);
      parts.push(n > 1 ? table[((b1 & 15) << 2) | (b2 >> 6)] : url ? "" : "=");
      parts.push(n > 2 ? table[b2 & 63] : url ? "" : "=");
    }
  } else {
    throw new TypeError("Unknown encoding: " + encoding);
  }
  return parts.join("");
}
"#;

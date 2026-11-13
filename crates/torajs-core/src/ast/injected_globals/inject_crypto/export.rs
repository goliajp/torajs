//! `crypto.subtle.exportKey` (Web Crypto §14.3.10) in the raw and jwk
//! formats for an AES-GCM or HMAC key, spliced into the key source with
//! HMAC spliced in, only for a program that spells `exportKey`.

/// The key's own copy of its usages ([[usages]]), which the array the
/// `usages` getter hands out does not reach.
const FIELD_AT: &str = "  #usages: any;\n";
const FIELD: &str = "  #ops: string[];\n";
const SLOT_AT: &str = "    this.#usages = __usages;\n";
const SLOT: &str = "    this.#ops = __usages.slice();\n";

/// The key class's way to its bytes for an export: null when the key is
/// not extractable, else a copy of the bytes (§29.4 / §31.6 Export Key,
/// raw) or the JsonWebKey of the jwk format, its members in the order a
/// dictionary converts to an object.
const EXPORT: &str = r#"  static __export(__k: any, __jwk: boolean): any {
    if (!__k.#extractable) {
      return null;
    }
    const __raw: any = __torajs_subtle_digest(4, __k.#raw);
    if (!__jwk) {
      return __raw;
    }
    let __alg: string = "";
    if (__k.#hash === 0) {
      __alg = "A" + __raw.byteLength * 8 + "GCM";
    } else {
      __alg = __k.#hash === 1 ? "HS256" : __k.#hash === 2 ? "HS384" : "HS512";
    }
    const __ops: string[] = [];
    for (const __u of __k.#ops) {
      __ops.push(__u);
    }
    return { alg: __alg, ext: true, k: __subtle_b64url_encode(__raw), key_ops: __ops, kty: "oct" };
  }
"#;

const FUNCTIONS: &str = r#"
// base64url (RFC 4648 §5) without padding
function __subtle_b64url_encode(__buf: any): string {
  const __v: Uint8Array = new Uint8Array(__buf);
  const __abc: string = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
  let __s: string = "";
  let __acc: number = 0;
  let __bits: number = 0;
  for (let __i = 0; __i < __v.length; __i++) {
    __acc = ((__acc << 8) | __v[__i]) & 0xffff;
    __bits = __bits + 8;
    while (__bits >= 6) {
      __bits = __bits - 6;
      __s = __s + __abc.charAt((__acc >> __bits) & 63);
    }
  }
  if (__bits > 0) {
    __s = __s + __abc.charAt((__acc << (6 - __bits)) & 63);
  }
  return __s;
}
"#;

/// §14.3.10 `exportKey` as a method of `__SubtleCrypto`: the WebIDL
/// conversions (a format that is no KeyFormat, a key that is no
/// CryptoKey: TypeErrors), then a key that is not extractable an
/// InvalidAccessError before a format the key's algorithm does not
/// export (spki, pkcs8) a NotSupportedError.
pub(super) const METHOD: &str = r#"  exportKey(__format: any, __key: any): Promise<any> {
    try {
      const __fmt: string = `${__format}`;
      if (__fmt !== "raw" && __fmt !== "spki" && __fmt !== "pkcs8" && __fmt !== "jwk") {
        return Promise.reject(new TypeError("The format argument is not a KeyFormat"));
      }
      if (!__CryptoKey.__is(__key)) {
        return Promise.reject(new TypeError("The key argument must be a CryptoKey"));
      }
      const __out: any = __CryptoKey.__export(__key, __fmt === "jwk");
      if (__out === null) {
        return Promise.reject(__DOMException_new("The key is not extractable", "InvalidAccessError"));
      }
      if (__fmt !== "raw" && __fmt !== "jwk") {
        return Promise.reject(__DOMException_new("The format is not supported for a secret key", "NotSupportedError"));
      }
      return Promise.resolve(__out);
    } catch (__e) {
      return Promise.reject(__e);
    }
  }
"#;

/// The key source (with HMAC spliced in) with the export splice: the
/// usages' copy, the static beside the others, and the encoder.
pub(super) fn key_src(src: &str) -> String {
    let src = src.replacen(FIELD_AT, &format!("{FIELD_AT}{FIELD}"), 1);
    let src = src.replacen(SLOT_AT, &format!("{SLOT_AT}{SLOT}"), 1);
    let src = src.replacen("  static {\n", &format!("{EXPORT}  static {{\n"), 1);
    format!("{src}{FUNCTIONS}")
}

#[cfg(test)]
mod tests {
    use super::super::hmac;
    use super::super::keys::KEY_SRC;
    use super::key_src;

    #[test]
    fn the_static_lands_in_the_class() {
        let src = key_src(&hmac::key_src(KEY_SRC));
        assert_eq!(src.matches("static __export(").count(), 1);
        assert_eq!(src.matches("  #ops: string[];\n").count(), 1);
        assert_eq!(src.matches("this.#ops = __usages.slice();").count(), 1);
        assert!(src.find("static __export(") < src.find("  static {\n"));
    }
}

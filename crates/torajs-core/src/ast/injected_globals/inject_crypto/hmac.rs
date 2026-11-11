//! HMAC for `crypto.subtle` (Web Crypto §31): importKey in the raw
//! format, `sign` and `verify`, spliced into the AES-GCM key source of
//! `keys` only for a program that also spells `sign` or `verify`. A
//! program that does not gets that source unchanged.

/// The key class's slots for HMAC: the two usages and the hash id
/// (`__torajs_subtle_digest_alg`'s, 0 for an AES-GCM key).
const FIELDS: &str = "  #sign: boolean;\n  #verify: boolean;\n  #hash: number;\n";

/// §31.4 `HmacKeyAlgorithm`: its members name, hash, length in the order
/// a dictionary converts to an object (inherited first, then sorted).
const ALGORITHM: &str = r#"    if (__hash === 0) {
      this.#algorithm = { name: "AES-GCM", length: __bits };
    } else {
      const __hname: string = __hash === 1 ? "SHA-256" : __hash === 2 ? "SHA-384" : "SHA-512";
      this.#algorithm = { name: "HMAC", hash: { name: __hname }, length: __bits };
    }
"#;

const SLOTS: &str = r#"    this.#sign = __usages.includes("sign");
    this.#verify = __usages.includes("verify");
    this.#hash = __hash;
"#;

/// The HMAC operation behind `sign` and `verify`. Only an HMAC key holds
/// either usage, so the usage check also answers §14.3.3 step 9 (the
/// key's algorithm is the normalized one), an InvalidAccessError too.
const MAC: &str = r#"  // null when the key's usages do not allow the operation; the
  // kernel's mode is assigned from literals only, as in __op
  static __mac(__k: any, __verify: boolean, __sig: any, __data: any): any {
    const __allowed: boolean = __verify ? __k.#verify : __k.#sign;
    if (!__allowed) {
      return null;
    }
    let __mode: number = 1;
    if (__k.#hash === 2) {
      __mode = 2;
    } else if (__k.#hash === 3) {
      __mode = 3;
    }
    if (__verify) {
      __mode = __mode + 8;
    }
    return __torajs_subtle_hmac(__mode, __k.#raw, __data, __sig);
  }
"#;

/// The functions behind importKey's HMAC branch and `sign` / `verify`.
const FUNCTIONS: &str = r#"
// §18.4 step 5: the registered name matches ASCII case-insensitively
function __subtle_is_hmac(__s: string): boolean {
  const __want: string = "hmac";
  if (__s.length !== __want.length) {
    return false;
  }
  for (let __i = 0; __i < __want.length; __i++) {
    let __c: number = __s.charCodeAt(__i);
    if (__c >= 65 && __c <= 90) {
      __c = __c + 32;
    }
    if (__c !== __want.charCodeAt(__i)) {
      return false;
    }
  }
  return true;
}

// §14.3.9 importKey with HMAC, after the arguments' conversions and the
// name's lookup: the rest of the conversion to HmacImportParams (name
// again, the required hash, length as an [EnforceRange] unsigned long),
// the hash normalized for digest, the key data checked against the
// format and copied, then §31.6.4 Import Key (a zero length member, a
// usage other than sign or verify, a format other than raw, empty key
// data, a length member past the data or short of its last byte) and
// no usage at all
function __subtle_import_hmac(__fmt: string, __source: boolean, __keyData: any, __alg: any, __ext: boolean, __given: string[]): Promise<any> {
  if (typeof __alg === "string") {
    return Promise.reject(new TypeError("HmacImportParams: hash: Missing"));
  }
  const __again: any = __alg.name;
  if (__again === undefined) {
    return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
  }
  const __name: string = `${__again}`;
  const __h: any = __alg.hash;
  if (__h === undefined) {
    return Promise.reject(new TypeError("HmacImportParams: hash: Missing"));
  }
  let __hash: any = __h;
  if (__h === null || (typeof __h !== "object" && typeof __h !== "function")) {
    __hash = `${__h}`;
  }
  const __l: any = __alg.length;
  let __bits: number = -1;
  if (__l !== undefined) {
    const __t: number = +__l;
    if (!Number.isFinite(__t)) {
      return Promise.reject(new TypeError("HmacImportParams: length: not a finite number"));
    }
    __bits = Math.trunc(__t);
    if (__bits < 0 || __bits > 4294967295) {
      return Promise.reject(new TypeError("HmacImportParams: length: outside the unsigned long range"));
    }
  }
  let __hn: string = "";
  if (typeof __hash === "string") {
    __hn = __hash;
  } else {
    const __x: any = __hash.name;
    if (__x === undefined) {
      return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
    }
    __hn = `${__x}`;
  }
  const __id: number = __torajs_subtle_digest_alg(__hn);
  if (__id === 0) {
    return Promise.reject(__DOMException_new("Unrecognized algorithm name", "NotSupportedError"));
  }
  let __bytes: any = undefined;
  if (__fmt === "jwk") {
    if (__source) {
      return Promise.reject(new TypeError("The jwk format takes a JsonWebKey"));
    }
  } else {
    if (!__source) {
      return Promise.reject(new TypeError("The " + __fmt + " format takes a BufferSource"));
    }
    __bytes = __torajs_subtle_digest(4, __keyData);
  }
  if (__bits === 0) {
    return Promise.reject(__DOMException_new("An HMAC key length is not zero", "DataError"));
  }
  const __usages: string[] = [];
  for (const __u of ["encrypt", "decrypt", "sign", "verify", "deriveKey", "deriveBits", "wrapKey", "unwrapKey"]) {
    if (__given.includes(__u)) {
      __usages.push(__u);
    }
  }
  for (const __u of __usages) {
    if (__u !== "sign" && __u !== "verify") {
      return Promise.reject(__DOMException_new("A usage is not allowed for an HMAC key", "SyntaxError"));
    }
  }
  if (__fmt !== "raw") {
    return Promise.reject(__DOMException_new("The format is not supported for an HMAC key", "NotSupportedError"));
  }
  let __len: number = __bytes.byteLength * 8;
  if (__len === 0) {
    return Promise.reject(__DOMException_new("An HMAC key is not empty", "DataError"));
  }
  if (__bits !== -1) {
    if (__bits > __len || __bits <= __len - 8) {
      return Promise.reject(__DOMException_new("The length does not match the key data", "DataError"));
    }
    __len = __bits;
    if (__len % 8 !== 0) {
      // the key is the data's first length bits: clear the rest of its last byte
      const __v: Uint8Array = new Uint8Array(__bytes);
      const __i: number = __v.length - 1;
      __v[__i] = __v[__i] & ((0xff << (8 - (__len % 8))) & 0xff);
    }
  }
  if (__usages.length === 0) {
    return Promise.reject(__DOMException_new("A secret key needs at least one usage", "SyntaxError"));
  }
  return Promise.resolve(new __CryptoKey(__CRYPTO_KEY_TOKEN, __bytes, __ext, __len, __usages, __id));
}

// §14.3.3 sign / §14.3.4 verify with HMAC: the WebIDL conversions of the
// arguments, the normalization (HMAC takes no parameters), the copies of
// the signature and the data, the key's usages, then the operation
function __subtle_hmac(__algorithm: any, __key: any, __signature: any, __data: any, __verify: boolean): Promise<any> {
  try {
    let __alg: any = __algorithm;
    if (__algorithm === null || (typeof __algorithm !== "object" && typeof __algorithm !== "function")) {
      __alg = `${__algorithm}`;
    }
    if (!__CryptoKey.__is(__key)) {
      return Promise.reject(new TypeError("The key argument must be a CryptoKey"));
    }
    if (__verify) {
      __torajs_subtle_digest(0, __signature);
    }
    __torajs_subtle_digest(0, __data);
    let __name: string = "";
    if (typeof __alg === "string") {
      __name = __alg;
    } else {
      const __n: any = __alg.name;
      if (__n === undefined) {
        return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
      }
      __name = `${__n}`;
    }
    if (!__subtle_is_hmac(__name)) {
      return Promise.reject(__DOMException_new("Unrecognized algorithm name", "NotSupportedError"));
    }
    let __sig: any = undefined;
    if (__verify) {
      __sig = __torajs_subtle_digest(4, __signature);
    }
    const __bytes: any = __torajs_subtle_digest(4, __data);
    const __out: any = __CryptoKey.__mac(__key, __verify, __sig, __bytes);
    if (__out === null) {
      return Promise.reject(__DOMException_new("The key does not allow this operation", "InvalidAccessError"));
    }
    return Promise.resolve(__out);
  } catch (__e) {
    return Promise.reject(__e);
  }
}
"#;

/// importKey's branch to HMAC, before AES-GCM's name check.
const IMPORT_BRANCH: &str = r#"      if (__subtle_is_hmac(__name)) {
        return __subtle_import_hmac(__fmt, __source, __keyData, __alg, __ext, __given);
      }
"#;

const METHODS: &str = r#"  sign(__algorithm: any, __key: any, __data: any): Promise<any> {
    return __subtle_hmac(__algorithm, __key, undefined, __data, false);
  }
  verify(__algorithm: any, __key: any, __signature: any, __data: any): Promise<any> {
    return __subtle_hmac(__algorithm, __key, __signature, __data, true);
  }
"#;

/// The key class and its functions with HMAC spliced in.
pub(super) fn key_src(src: &str) -> String {
    let src = src.replacen(
        "  #decrypt: boolean;\n",
        &format!("  #decrypt: boolean;\n{FIELDS}"),
        1,
    );
    let src = src.replacen(
        "__usages: string[]) {",
        "__usages: string[], __hash: number) {",
        1,
    );
    let src = src.replacen(
        "    this.#algorithm = { name: \"AES-GCM\", length: __bits };\n",
        ALGORITHM,
        1,
    );
    let decrypt = "    this.#decrypt = __usages.includes(\"decrypt\");\n";
    let src = src.replacen(decrypt, &format!("{decrypt}{SLOTS}"), 1);
    let src = src.replacen("  static {\n", &format!("{MAC}  static {{\n"), 1);
    format!("{src}{FUNCTIONS}")
}

/// The SubtleCrypto key methods with HMAC spliced in: importKey's
/// branch, the AES-GCM key's hash id, `sign` and `verify`.
pub(super) fn key_methods(src: &str) -> String {
    let aes = "      if (!__subtle_is_aes_gcm(__name)) {\n";
    let src = src.replacen(aes, &format!("{IMPORT_BRANCH}{aes}"), 1);
    let src = src.replacen("__len * 8, __usages))", "__len * 8, __usages, 0))", 1);
    format!("{src}{METHODS}")
}

#[cfg(test)]
mod tests {
    use super::super::keys::{KEY_METHODS, KEY_SRC};
    use super::{key_methods, key_src};

    /// Every splice lands: each anchor is in the AES-GCM source once.
    #[test]
    fn every_splice_lands() {
        let src = key_src(KEY_SRC);
        for want in [
            "#hash: number;",
            "__usages: string[], __hash: number) {",
            "name: \"HMAC\", hash:",
            "this.#hash = __hash;",
            "static __mac(",
            "function __subtle_import_hmac(",
        ] {
            assert_eq!(src.matches(want).count(), 1, "{want}");
        }
        let methods = key_methods(KEY_METHODS);
        for want in [
            "return __subtle_import_hmac(",
            "__len * 8, __usages, 0))",
            "sign(__algorithm",
            "verify(__algorithm",
        ] {
            assert_eq!(methods.matches(want).count(), 1, "{want}");
        }
    }
}

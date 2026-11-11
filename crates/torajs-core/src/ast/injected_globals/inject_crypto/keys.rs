//! The key operations of `crypto.subtle` for AES-GCM, injected only
//! for a program that spells `importKey`, `encrypt` or `decrypt`.

/// §13 `CryptoKey` for an AES-GCM secret key. The internal slots are
/// private fields; `algorithm` and `usages` answer the one object each
/// that the key caches, as the attributes do. The two statics are how
/// the operations reach the slots: a brand check, and the operation
/// itself, which checks the key's usages first. Neither hands out the
/// key bytes, so a program that reaches the class through
/// `key.constructor` can do no more than `subtle` lets it; the
/// constructor refuses any caller without the token (WebIDL: the
/// interface has no constructor).
pub(super) const KEY_SRC: &str = r#"
const __CRYPTO_KEY_TOKEN: any = {};
class __CryptoKey {
  #raw: any;
  #extractable: boolean;
  #algorithm: any;
  #usages: any;
  #encrypt: boolean;
  #decrypt: boolean;
  constructor(__token: any, __raw: any, __extractable: boolean, __bits: number, __usages: string[]) {
    if (__token !== __CRYPTO_KEY_TOKEN) {
      throw new TypeError("Illegal constructor");
    }
    this.#raw = __raw;
    this.#extractable = __extractable;
    this.#algorithm = { name: "AES-GCM", length: __bits };
    this.#usages = __usages;
    this.#encrypt = __usages.includes("encrypt");
    this.#decrypt = __usages.includes("decrypt");
  }
  get type(): string {
    return "secret";
  }
  get extractable(): boolean {
    return this.#extractable;
  }
  get algorithm(): any {
    return this.#algorithm;
  }
  get usages(): any {
    return this.#usages;
  }
  static __is(__k: any): boolean {
    return __k !== null && (typeof __k === "object" || typeof __k === "function") && #raw in __k;
  }
  // null when the key's usages do not allow the operation, undefined
  // when AES-GCM fails (a tag length it does not take included). The
  // kernel's mode is assigned from literals only: a number parameter
  // of a static method no live code calls is lowered as any, which a
  // kernel's number parameter does not take
  static __op(__k: any, __decrypt: boolean, __tag: number, __iv: any, __aad: any, __data: any): any {
    const __allowed: boolean = __decrypt ? __k.#decrypt : __k.#encrypt;
    if (!__allowed) {
      return null;
    }
    let __mode: number = 0;
    if (__tag === 128) {
      __mode = 16;
    } else if (__tag === 120) {
      __mode = 15;
    } else if (__tag === 112) {
      __mode = 14;
    } else if (__tag === 104) {
      __mode = 13;
    } else if (__tag === 96) {
      __mode = 12;
    } else if (__tag === 64) {
      __mode = 8;
    } else if (__tag === 32) {
      __mode = 4;
    }
    if (__mode === 0) {
      return undefined;
    }
    if (__decrypt) {
      __mode = __mode + 32;
    }
    return __torajs_subtle_aes_gcm(__mode, __k.#raw, __iv, __aad, __data);
  }
  static {
    for (const __n of ["type", "extractable", "algorithm", "usages"]) {
      Object.defineProperty(__CryptoKey.prototype, __n, { enumerable: true });
    }
    Object.defineProperty(__CryptoKey.prototype, Symbol.toStringTag, {
      value: "CryptoKey",
      configurable: true,
    });
  }
}

// §18.4 step 5: the registered name matches ASCII case-insensitively
function __subtle_is_aes_gcm(__s: string): boolean {
  const __want: string = "aes-gcm";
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

// §14.3.1 encrypt / §14.3.2 decrypt with AES-GCM (§29.4): the WebIDL
// conversions of the arguments, the normalization to AesGcmParams (its
// members read in order: name, additionalData, iv, tagLength), the copy
// of the data, the key's usages, then the operation
function __subtle_aes_gcm(__algorithm: any, __key: any, __data: any, __decrypt: boolean): Promise<any> {
  try {
    let __alg: any = __algorithm;
    if (__algorithm === null || (typeof __algorithm !== "object" && typeof __algorithm !== "function")) {
      __alg = `${__algorithm}`;
    }
    if (!__CryptoKey.__is(__key)) {
      return Promise.reject(new TypeError("The key argument must be a CryptoKey"));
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
    if (!__subtle_is_aes_gcm(__name)) {
      return Promise.reject(__DOMException_new("Unrecognized algorithm name", "NotSupportedError"));
    }
    if (typeof __alg === "string") {
      return Promise.reject(new TypeError("AesGcmParams: iv: Missing"));
    }
    const __again: any = __alg.name;
    if (__again === undefined) {
      return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
    }
    __name = `${__again}`;
    const __aad: any = __alg.additionalData;
    if (__aad !== undefined) {
      __torajs_subtle_digest(0, __aad);
    }
    const __iv: any = __alg.iv;
    if (__iv === undefined) {
      return Promise.reject(new TypeError("AesGcmParams: iv: Missing"));
    }
    __torajs_subtle_digest(0, __iv);
    const __tl: any = __alg.tagLength;
    let __tag: number = 128;
    if (__tl !== undefined) {
      const __t: number = +__tl;
      if (!Number.isFinite(__t)) {
        return Promise.reject(new TypeError("AesGcmParams: tagLength: not a finite number"));
      }
      __tag = Math.trunc(__t);
      if (__tag < 0 || __tag > 255) {
        return Promise.reject(new TypeError("AesGcmParams: tagLength: outside the octet range"));
      }
    }
    const __bytes: any = __torajs_subtle_digest(4, __data);
    const __out: any = __CryptoKey.__op(__key, __decrypt, __tag, __iv, __aad, __bytes);
    if (__out === null) {
      return Promise.reject(__DOMException_new("The key does not allow this operation", "InvalidAccessError"));
    }
    if (__out === undefined) {
      return Promise.reject(__DOMException_new("The operation failed for an operation-specific reason", "OperationError"));
    }
    return Promise.resolve(__out);
  } catch (__e) {
    return Promise.reject(__e);
  }
}
"#;

/// §14.3.9 `importKey` for AES-GCM in the raw format, and `encrypt` /
/// `decrypt`, as methods of `__SubtleCrypto`. After the arguments'
/// conversions (the usages' iteration may run user code) the algorithm
/// is normalized (steps 2-3), then the key data is checked against the
/// format and its bytes copied (step 4); a usage outside AES-GCM's is a
/// SyntaxError before a bad length is a DataError. The key's usages are
/// the given ones in the order KeyUsage lists them (the normalized
/// value of step 9).
pub(super) const KEY_METHODS: &str = r#"
  importKey(__format: any, __keyData: any, __algorithm: any, __extractable: any, __keyUsages: any): Promise<any> {
    try {
      const __fmt: string = `${__format}`;
      if (__fmt !== "raw" && __fmt !== "spki" && __fmt !== "pkcs8" && __fmt !== "jwk") {
        return Promise.reject(new TypeError("The format argument is not a KeyFormat"));
      }
      let __source: boolean = true;
      try {
        __torajs_subtle_digest(0, __keyData);
      } catch (__e) {
        __source = false;
      }
      if (!__source && __keyData !== null && __keyData !== undefined && typeof __keyData !== "object" && typeof __keyData !== "function") {
        return Promise.reject(new TypeError("The keyData argument must be a BufferSource or a JsonWebKey"));
      }
      let __alg: any = __algorithm;
      if (__algorithm === null || (typeof __algorithm !== "object" && typeof __algorithm !== "function")) {
        __alg = `${__algorithm}`;
      }
      const __ext: boolean = __extractable ? true : false;
      if (__keyUsages === null || (typeof __keyUsages !== "object" && typeof __keyUsages !== "function")) {
        return Promise.reject(new TypeError("The keyUsages argument must be a sequence"));
      }
      const __all: string[] = ["encrypt", "decrypt", "sign", "verify", "deriveKey", "deriveBits", "wrapKey", "unwrapKey"];
      const __given: string[] = [];
      for (const __u of __keyUsages) {
        const __s: string = `${__u}`;
        if (!__all.includes(__s)) {
          return Promise.reject(new TypeError("A key usage is not a KeyUsage"));
        }
        __given.push(__s);
      }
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
      if (!__subtle_is_aes_gcm(__name)) {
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
      const __usages: string[] = [];
      for (const __u of __all) {
        if (__given.includes(__u)) {
          __usages.push(__u);
        }
      }
      for (const __u of __usages) {
        if (__u !== "encrypt" && __u !== "decrypt" && __u !== "wrapKey" && __u !== "unwrapKey") {
          return Promise.reject(__DOMException_new("A usage is not allowed for an AES-GCM key", "SyntaxError"));
        }
      }
      if (__fmt !== "raw") {
        return Promise.reject(__DOMException_new("The format is not supported for an AES-GCM key", "NotSupportedError"));
      }
      const __len: number = __bytes.byteLength;
      if (__len !== 16 && __len !== 24 && __len !== 32) {
        return Promise.reject(__DOMException_new("An AES key is 128, 192 or 256 bits long", "DataError"));
      }
      if (__usages.length === 0) {
        return Promise.reject(__DOMException_new("A secret key needs at least one usage", "SyntaxError"));
      }
      return Promise.resolve(new __CryptoKey(__CRYPTO_KEY_TOKEN, __bytes, __ext, __len * 8, __usages));
    } catch (__e) {
      return Promise.reject(__e);
    }
  }
  encrypt(__algorithm: any, __key: any, __data: any): Promise<any> {
    return __subtle_aes_gcm(__algorithm, __key, __data, false);
  }
  decrypt(__algorithm: any, __key: any, __data: any): Promise<any> {
    return __subtle_aes_gcm(__algorithm, __key, __data, true);
  }
"#;

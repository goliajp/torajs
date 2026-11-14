//! `crypto.subtle.generateKey` (Web Crypto §14.3.6) for AES-GCM and
//! HMAC, appended to the key source with HMAC spliced in, only for a
//! program that spells `generateKey`.

/// The functions behind `generateKey`.
pub(super) const FUNCTIONS: &str = r#"
// the WebIDL conversion of a sequence<KeyUsage>, then the normalized
// value of the usages: each once, in the order KeyUsage lists them
function __subtle_usages(__keyUsages: any): string[] {
  if (__keyUsages === null || (typeof __keyUsages !== "object" && typeof __keyUsages !== "function")) {
    throw new TypeError("The keyUsages argument must be a sequence");
  }
  const __all: string[] = ["encrypt", "decrypt", "sign", "verify", "deriveKey", "deriveBits", "wrapKey", "unwrapKey"];
  const __given: string[] = [];
  for (const __u of __keyUsages) {
    const __s: string = `${__u}`;
    if (!__all.includes(__s)) {
      throw new TypeError("A key usage is not a KeyUsage");
    }
    __given.push(__s);
  }
  const __usages: string[] = [];
  for (const __u of __all) {
    if (__given.includes(__u)) {
      __usages.push(__u);
    }
  }
  return __usages;
}

// the WebIDL conversion of a dictionary member typed [EnforceRange]
// unsigned short or unsigned long, whose largest value is __max
function __subtle_enforce_range(__v: any, __max: number, __what: string): number {
  const __t: number = +__v;
  if (!Number.isFinite(__t)) {
    throw new TypeError(__what + ": not a finite number");
  }
  const __i: number = Math.trunc(__t);
  if (__i < 0 || __i > __max) {
    throw new TypeError(__what + ": outside the range of its type");
  }
  return __i;
}

// a new key of __bits random bits, as the bytes that hold them with the
// rest of the last byte cleared; the kernel fills at most 65536 bytes a
// call and leaves a longer view untouched, so a long key is filled in
// views of that size
function __subtle_random_key(__bits: number): any {
  const __v: Uint8Array = new Uint8Array(Math.ceil(__bits / 8));
  for (let __o = 0; __o < __v.length; __o = __o + 65536) {
    __torajs_crypto_random_fill(__v.subarray(__o, __o + 65536));
  }
  if (__bits % 8 !== 0) {
    const __i: number = __v.length - 1;
    __v[__i] = __v[__i] & ((0xff << (8 - (__bits % 8))) & 0xff);
  }
  return __v.buffer;
}

// generateKey with HMAC, after the arguments' conversions and the name's
// lookup: the rest of the conversion to HmacKeyGenParams (name again,
// the required hash, length as an [EnforceRange] unsigned long), the hash
// normalized for digest, then §31.6 Generate Key (a usage other than sign
// or verify, a zero length member, the hash's block size when there is
// none) and §14.3.6 step 9 (no usage at all)
function __subtle_generate_hmac(__alg: any, __ext: boolean, __usages: string[]): Promise<any> {
  if (typeof __alg === "string") {
    return Promise.reject(new TypeError("HmacKeyGenParams: hash: Missing"));
  }
  const __again: any = __alg.name;
  if (__again === undefined) {
    return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
  }
  const __name: string = `${__again}`;
  const __h: any = __alg.hash;
  if (__h === undefined) {
    return Promise.reject(new TypeError("HmacKeyGenParams: hash: Missing"));
  }
  let __hash: any = __h;
  if (__h === null || (typeof __h !== "object" && typeof __h !== "function")) {
    __hash = `${__h}`;
  }
  const __l: any = __alg.length;
  let __bits: number = -1;
  if (__l !== undefined) {
    __bits = __subtle_enforce_range(__l, 4294967295, "HmacKeyGenParams: length");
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
  for (const __u of __usages) {
    if (__u !== "sign" && __u !== "verify") {
      return Promise.reject(__DOMException_new("A usage is not allowed for an HMAC key", "SyntaxError"));
    }
  }
  if (__bits === -1) {
    __bits = __id === 1 ? 512 : 1024;
  } else if (__bits === 0) {
    return Promise.reject(__DOMException_new("An HMAC key length is not zero", "OperationError"));
  }
  const __raw: any = __subtle_random_key(__bits);
  if (__usages.length === 0) {
    return Promise.reject(__DOMException_new("A secret key needs at least one usage", "SyntaxError"));
  }
  return Promise.resolve(new __CryptoKey(__CRYPTO_KEY_TOKEN, __raw, __ext, __bits, __usages, __id));
}
"#;

/// §14.3.6 `generateKey` as a method of `__SubtleCrypto`: the WebIDL
/// conversions of the arguments (the usages' iteration may run user
/// code, and a value that is no KeyUsage is a TypeError), the name's
/// lookup, then for AES-GCM the rest of the conversion to
/// AesKeyGenParams (name again, the required length as an
/// [EnforceRange] unsigned short) and §29.4 Generate Key (a usage outside
/// AES-GCM's, then a length other than 128, 192 or 256) before step 9
/// (no usage at all). Every error is a rejection.
pub(super) const METHOD: &str = r#"  generateKey(__algorithm: any, __extractable: any, __keyUsages: any): Promise<any> {
    try {
      let __alg: any = __algorithm;
      if (__algorithm === null || (typeof __algorithm !== "object" && typeof __algorithm !== "function")) {
        __alg = `${__algorithm}`;
      }
      const __ext: boolean = __extractable ? true : false;
      const __usages: string[] = __subtle_usages(__keyUsages);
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
      if (__subtle_is_hmac(__name)) {
        return __subtle_generate_hmac(__alg, __ext, __usages);
      }
      if (!__subtle_is_aes_gcm(__name)) {
        return Promise.reject(__DOMException_new("Unrecognized algorithm name", "NotSupportedError"));
      }
      if (typeof __alg === "string") {
        return Promise.reject(new TypeError("AesKeyGenParams: length: Missing"));
      }
      const __again: any = __alg.name;
      if (__again === undefined) {
        return Promise.reject(new TypeError("Algorithm: name: Missing or not a string"));
      }
      __name = `${__again}`;
      const __l: any = __alg.length;
      if (__l === undefined) {
        return Promise.reject(new TypeError("AesKeyGenParams: length: Missing"));
      }
      const __bits: number = __subtle_enforce_range(__l, 65535, "AesKeyGenParams: length");
      for (const __u of __usages) {
        if (__u !== "encrypt" && __u !== "decrypt" && __u !== "wrapKey" && __u !== "unwrapKey") {
          return Promise.reject(__DOMException_new("A usage is not allowed for an AES-GCM key", "SyntaxError"));
        }
      }
      if (__bits !== 128 && __bits !== 192 && __bits !== 256) {
        return Promise.reject(__DOMException_new("An AES key is 128, 192 or 256 bits long", "OperationError"));
      }
      const __raw: any = __subtle_random_key(__bits);
      if (__usages.length === 0) {
        return Promise.reject(__DOMException_new("A secret key needs at least one usage", "SyntaxError"));
      }
      return Promise.resolve(new __CryptoKey(__CRYPTO_KEY_TOKEN, __raw, __ext, __bits, __usages, 0));
    } catch (__e) {
      return Promise.reject(__e);
    }
  }
"#;

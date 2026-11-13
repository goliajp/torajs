//! The jwk format of `importKey` (Web Crypto §14.3.9) for an `oct`
//! JsonWebKey of AES-GCM (§29.4 Import Key) or HMAC (§31.6 Import Key),
//! spliced into the key source with HMAC spliced in, only for a program
//! that spells `jwk`.

/// The functions behind the jwk branches.
const FUNCTIONS: &str = r#"
// the WebIDL conversion of a JsonWebKey: the members the import reads,
// in the lexicographic order a dictionary's members convert in
function __subtle_jwk_dict(__d: any): any {
  const __o: any = { alg: undefined, ext: undefined, k: undefined, key_ops: undefined, kty: undefined, use: undefined };
  if (__d === null || __d === undefined) {
    return __o;
  }
  const __alg: any = __d.alg;
  if (__alg !== undefined) {
    __o.alg = `${__alg}`;
  }
  const __ext: any = __d.ext;
  if (__ext !== undefined) {
    __o.ext = __ext ? true : false;
  }
  const __k: any = __d.k;
  if (__k !== undefined) {
    __o.k = `${__k}`;
  }
  const __ops: any = __d.key_ops;
  if (__ops !== undefined) {
    if (__ops === null || (typeof __ops !== "object" && typeof __ops !== "function")) {
      throw new TypeError("JsonWebKey: key_ops: not a sequence");
    }
    const __list: string[] = [];
    for (const __op of __ops) {
      __list.push(`${__op}`);
    }
    __o.key_ops = __list;
  }
  const __kty: any = __d.kty;
  if (__kty !== undefined) {
    __o.kty = `${__kty}`;
  }
  const __use: any = __d.use;
  if (__use !== undefined) {
    __o.use = `${__use}`;
  }
  return __o;
}

// base64url (RFC 4648 §5) with every trailing "=" omitted, as RFC 7515
// §2 defines the JWS/JWK encoding; null for anything else, padding
// included
function __subtle_b64url_decode(__s: string): any {
  const __n: number = __s.length;
  if (__n % 4 === 1) {
    return null;
  }
  const __out: Uint8Array = new Uint8Array(Math.floor((__n * 3) / 4));
  let __acc: number = 0;
  let __bits: number = 0;
  let __j: number = 0;
  for (let __i = 0; __i < __n; __i++) {
    const __c: number = __s.charCodeAt(__i);
    let __v: number = -1;
    if (__c >= 65 && __c <= 90) {
      __v = __c - 65;
    } else if (__c >= 97 && __c <= 122) {
      __v = __c - 71;
    } else if (__c >= 48 && __c <= 57) {
      __v = __c + 4;
    } else if (__c === 45) {
      __v = 62;
    } else if (__c === 95) {
      __v = 63;
    }
    if (__v < 0) {
      return null;
    }
    __acc = ((__acc << 6) | __v) & 0xffff;
    __bits = __bits + 6;
    if (__bits >= 8) {
      __bits = __bits - 8;
      __out[__j] = (__acc >> __bits) & 0xff;
      __j = __j + 1;
    }
  }
  return __out.buffer;
}

function __subtle_data_error(__why: string): any {
  return __DOMException_new(__why, "DataError");
}

// the steps of either algorithm before the alg member: kty, then k and
// its decoding
function __subtle_jwk_oct(__jwk: any): any {
  if (__jwk.kty !== "oct") {
    throw __subtle_data_error("The JWK kty is not oct");
  }
  if (__jwk.k === undefined) {
    throw __subtle_data_error("The JWK has no k");
  }
  const __bytes: any = __subtle_b64url_decode(__jwk.k);
  if (__bytes === null) {
    throw __subtle_data_error("The JWK k is not base64url");
  }
  return __bytes;
}

// the steps after the alg member: use (only for a key given a usage),
// key_ops (no value twice, RFC 7517 §4.3, and every usage among them),
// then ext
function __subtle_jwk_tail(__jwk: any, __usages: string[], __ext: boolean, __use: string): void {
  if (__usages.length !== 0 && __jwk.use !== undefined && __jwk.use !== __use) {
    throw __subtle_data_error("The JWK use does not allow the usages");
  }
  const __ops: any = __jwk.key_ops;
  if (__ops !== undefined) {
    for (let __i = 0; __i < __ops.length; __i++) {
      if (__ops.indexOf(__ops[__i]) !== __i) {
        throw __subtle_data_error("The JWK key_ops holds a value twice");
      }
    }
    for (const __u of __usages) {
      if (!__ops.includes(__u)) {
        throw __subtle_data_error("The JWK key_ops does not allow the usages");
      }
    }
  }
  if (__jwk.ext === false && __ext) {
    throw __subtle_data_error("The JWK is not extractable");
  }
}

// §29.4 AES-GCM Import Key, format jwk: the key bytes
function __subtle_jwk_aes(__jwk: any, __usages: string[], __ext: boolean): any {
  const __bytes: any = __subtle_jwk_oct(__jwk);
  const __len: number = __bytes.byteLength;
  let __want: string = "";
  if (__len === 16) {
    __want = "A128GCM";
  } else if (__len === 24) {
    __want = "A192GCM";
  } else if (__len === 32) {
    __want = "A256GCM";
  } else {
    throw __subtle_data_error("An AES key is 128, 192 or 256 bits long");
  }
  if (__jwk.alg !== undefined && __jwk.alg !== __want) {
    throw __subtle_data_error("The JWK alg does not match the key");
  }
  __subtle_jwk_tail(__jwk, __usages, __ext, "enc");
  return __bytes;
}

// §31.6 HMAC Import Key, format jwk: the key bytes, for the hash id __id
function __subtle_jwk_hmac(__jwk: any, __id: number, __usages: string[], __ext: boolean): any {
  const __bytes: any = __subtle_jwk_oct(__jwk);
  const __want: string = __id === 1 ? "HS256" : __id === 2 ? "HS384" : "HS512";
  if (__jwk.alg !== undefined && __jwk.alg !== __want) {
    throw __subtle_data_error("The JWK alg does not match the hash");
  }
  __subtle_jwk_tail(__jwk, __usages, __ext, "sig");
  return __bytes;
}
"#;

/// importKey converts key data that is no BufferSource to a JsonWebKey
/// where the WebIDL union does, before the algorithm.
const CONVERT_AT: &str = "        return Promise.reject(new TypeError(\"The keyData argument must be a BufferSource or a JsonWebKey\"));\n      }\n";
const CONVERT: &str =
    "      if (!__source) {\n        __keyData = __subtle_jwk_dict(__keyData);\n      }\n";

const AES_AT: &str = "      if (__fmt !== \"raw\") {\n        return Promise.reject(__DOMException_new(\"The format is not supported for an AES-GCM key\"";
const AES_BRANCH: &str = "      if (__fmt === \"jwk\") {\n        __bytes = __subtle_jwk_aes(__keyData, __usages, __ext);\n      } else ";

const HMAC_AT: &str = "  if (__fmt !== \"raw\") {\n    return Promise.reject(__DOMException_new(\"The format is not supported for an HMAC key\"";
const HMAC_BRANCH: &str = "  if (__fmt === \"jwk\") {\n    __bytes = __subtle_jwk_hmac(__keyData, __id, __usages, __ext);\n  } else ";

/// The key source and the SubtleCrypto key methods (both with HMAC
/// spliced in) with the jwk branches spliced in.
pub(super) fn splice(key_src: &str, methods: &str) -> (String, String) {
    let methods = methods.replacen(CONVERT_AT, &format!("{CONVERT_AT}{CONVERT}"), 1);
    let methods = methods.replacen(AES_AT, &format!("{AES_BRANCH}{}", AES_AT.trim_start()), 1);
    let key_src = key_src.replacen(
        HMAC_AT,
        &format!("{HMAC_BRANCH}{}", HMAC_AT.trim_start()),
        1,
    );
    (format!("{key_src}{FUNCTIONS}"), methods)
}

#[cfg(test)]
mod tests {
    use super::super::hmac::{key_methods, key_src};
    use super::super::keys::{KEY_METHODS, KEY_SRC};
    use super::splice;

    /// Every splice lands: each anchor is in the source once.
    #[test]
    fn every_splice_lands() {
        let (src, methods) = splice(&key_src(KEY_SRC), &key_methods(KEY_METHODS));
        for want in [
            "} else if (__fmt !== \"raw\") {\n    return",
            "__bytes = __subtle_jwk_hmac(",
            "function __subtle_jwk_aes(",
        ] {
            assert_eq!(src.matches(want).count(), 1, "{want}");
        }
        for want in [
            "__keyData = __subtle_jwk_dict(__keyData);",
            "} else if (__fmt !== \"raw\") {\n        return",
            "__bytes = __subtle_jwk_aes(",
        ] {
            assert_eq!(methods.matches(want).count(), 1, "{want}");
        }
    }
}

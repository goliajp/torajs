// importKey in the jwk format rejects instead of throwing (§14.3.9).
// Key data that is no BufferSource converts to a JsonWebKey first
// (undefined and null to an empty one; key_ops that is no sequence a
// TypeError); a BufferSource in the jwk format is a TypeError. Then
// Import Key (§29.4, §31.6): a usage the algorithm does not allow a
// SyntaxError before anything in the key is looked at; a kty other than
// oct, no k, a k that is not base64url, an AES key of another length, an
// alg that does not match the key (AES) or the hash (HMAC), a use other
// than enc / sig for a key given a usage, key_ops that miss a usage or
// hold one value twice, ext false for an extractable key, an empty HMAC
// key, a length member that does not match the data: DataErrors; no
// usage at all a SyntaxError last.
// bun 1.4.4 takes key_ops that hold a value twice and rejects one that
// is no KeyUsage with a TypeError. JsonWebKey types key_ops as
// sequence<DOMString>, and §29.4 Import Key throws a DataError for
// key_ops that are invalid under RFC 7517 (§4.3: no value twice), so
// those two lines of the expected output are the specification's.
async function attempt(label: string, run: () => Promise<any>): Promise<void> {
  let p: Promise<any>;
  try {
    p = run();
  } catch (e) {
    console.log(label, "threw synchronously");
    return;
  }
  try {
    const v = await p;
    console.log(label, "resolved", JSON.stringify(v.algorithm), JSON.stringify(v.usages));
  } catch (e: any) {
    console.log(label, e instanceof Error, e.name);
  }
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const k16 = "AAECAwQFBgcICQoLDA0ODw";
  const k32 = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
  const g = "AES-GCM";
  const enc: any[] = ["encrypt"];
  await attempt("aes-alg-other-length", () => s.importKey("jwk", { kty: "oct", k: k16, alg: "A256GCM" }, g, true, enc));
  await attempt("aes-alg-cbc", () => s.importKey("jwk", { kty: "oct", k: k16, alg: "A128CBC" }, g, true, enc));
  await attempt("aes-kty-rsa", () => s.importKey("jwk", { kty: "RSA", k: k16 }, g, true, enc));
  await attempt("aes-no-kty", () => s.importKey("jwk", { k: k16 } as any, g, true, enc));
  await attempt("aes-no-k", () => s.importKey("jwk", { kty: "oct" }, g, true, enc));
  await attempt("aes-bad-k", () => s.importKey("jwk", { kty: "oct", k: "!!!!" }, g, true, enc));
  await attempt("aes-k-standard-base64", () => s.importKey("jwk", { kty: "oct", k: "+/+/+/+/+/+/+/+/+/+/+w" }, g, true, enc));
  await attempt("aes-k-one-char-past", () => s.importKey("jwk", { kty: "oct", k: k16 + "A" }, g, true, enc));
  await attempt("aes-k-10-bytes", () => s.importKey("jwk", { kty: "oct", k: "AAECAwQFBgcICQ" }, g, true, enc));
  await attempt("aes-use-sig", () => s.importKey("jwk", { kty: "oct", k: k16, use: "sig" }, g, true, enc));
  await attempt("aes-use-sig-no-usage", () => s.importKey("jwk", { kty: "oct", k: k16, use: "sig" }, g, true, []));
  await attempt("aes-key-ops-miss", () => s.importKey("jwk", { kty: "oct", k: k16, key_ops: ["decrypt"] }, g, true, enc));
  await attempt("aes-key-ops-twice", () => s.importKey("jwk", { kty: "oct", k: k16, key_ops: ["encrypt", "encrypt"] }, g, true, enc));
  await attempt("aes-key-ops-other", () => s.importKey("jwk", { kty: "oct", k: k16, key_ops: ["encrypt", "foo"] }, g, true, enc));
  await attempt("aes-ext-false", () => s.importKey("jwk", { kty: "oct", k: k16, ext: false }, g, true, enc));
  await attempt("aes-ext-empty-string", () => s.importKey("jwk", { kty: "oct", k: k16, ext: "" } as any, g, true, enc));
  await attempt("aes-sign", () => s.importKey("jwk", { kty: "oct", k: k16 }, g, true, ["sign"]));
  await attempt("aes-sign-bad-kty", () => s.importKey("jwk", { kty: "RSA" }, g, true, ["sign"]));
  await attempt("aes-no-usage", () => s.importKey("jwk", { kty: "oct", k: k16 }, g, true, []));
  await attempt("aes-no-usage-bad-kty", () => s.importKey("jwk", { kty: "x", k: k16 }, g, true, []));
  await attempt("jwk-undefined", () => s.importKey("jwk", undefined as any, g, true, enc));
  await attempt("jwk-null", () => s.importKey("jwk", null as any, g, true, enc));
  await attempt("jwk-string", () => s.importKey("jwk", "x" as any, g, true, enc));
  await attempt("jwk-bytes", () => s.importKey("jwk", new Uint8Array(16) as any, g, true, enc));
  await attempt("jwk-key-ops-number", () => s.importKey("jwk", { kty: "oct", k: k16, key_ops: 5 } as any, g, true, enc));
  await attempt("raw-from-jwk", () => s.importKey("raw", { kty: "oct", k: k16 } as any, g, true, enc));
  const h = { name: "HMAC", hash: "SHA-256" };
  await attempt("hmac-alg-other-hash", () => s.importKey("jwk", { kty: "oct", k: k32, alg: "HS384" }, h, true, ["sign"]));
  await attempt("hmac-use-enc", () => s.importKey("jwk", { kty: "oct", k: k32, use: "enc" }, h, true, ["sign"]));
  await attempt("hmac-key-ops-miss", () => s.importKey("jwk", { kty: "oct", k: k32, key_ops: ["verify"] }, h, true, ["sign"]));
  await attempt("hmac-ext-false", () => s.importKey("jwk", { kty: "oct", k: k32, ext: false }, h, true, ["sign"]));
  await attempt("hmac-empty-k", () => s.importKey("jwk", { kty: "oct", k: "" }, h, true, ["sign"]));
  await attempt("hmac-length-short", () => s.importKey("jwk", { kty: "oct", k: k32 }, { ...h, length: 128 }, true, ["sign"]));
  await attempt("hmac-encrypt", () => s.importKey("jwk", { kty: "oct", k: k32 }, h, true, ["encrypt"]));
  await attempt("hmac-kty-ec", () => s.importKey("jwk", { kty: "EC", k: k32 }, h, true, ["sign"]));
  await attempt("hmac-no-k", () => s.importKey("jwk", { kty: "oct" }, h, true, ["sign"]));
  await attempt("hmac-no-usage", () => s.importKey("jwk", { kty: "oct", k: k32 }, h, true, []));
}
main();

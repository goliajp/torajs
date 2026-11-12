// The HMAC key operations reject instead of throwing. importKey (§14.3.9,
// §31.6.4): a missing hash, a hash that is no dictionary with a name, a
// length outside the unsigned long range a TypeError; a hash digest does
// not register a NotSupportedError; a zero length member a DataError
// before a usage other than sign or verify is a SyntaxError; a format
// other than raw a NotSupportedError; empty key data, a length past the
// data or not within its last byte a DataError; no usage a SyntaxError.
// sign / verify (§14.3.3, §14.3.4): a key that is not a CryptoKey, data
// or a signature that is no BufferSource a TypeError; a name other than
// HMAC a NotSupportedError; a key of another algorithm or without the
// usage an InvalidAccessError; a signature of another length is false.
// bun 1.4.4 answers length-zero with a SyntaxError (it checks the usages
// first) and length-past with a NotSupportedError; §31.6.4 Import Key
// throws a DataError for a zero length member before it looks at the
// usages, and a DataError for a length member past the data's length, so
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
    console.log(label, "resolved", typeof v === "boolean" ? v : typeof v);
  } catch (e: any) {
    console.log(label, e instanceof Error, e.name);
  }
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const raw = new Uint8Array(32);
  const hmac = { name: "HMAC", hash: "SHA-256" };
  await attempt("string-alg", () => s.importKey("raw", raw, "HMAC", false, ["sign"]));
  await attempt("no-hash", () => s.importKey("raw", raw, { name: "HMAC" } as any, false, ["sign"]));
  await attempt("hash-no-name", () => s.importKey("raw", raw, { name: "HMAC", hash: {} } as any, false, ["sign"]));
  await attempt("hash-unknown", () => s.importKey("raw", raw, { name: "HMAC", hash: "SHA-999" }, false, ["sign"]));
  await attempt("hash-is-hmac", () => s.importKey("raw", raw, { name: "HMAC", hash: "HMAC" }, false, ["sign"]));
  await attempt("length-nan", () => s.importKey("raw", raw, { name: "HMAC", hash: "SHA-256", length: NaN }, false, ["sign"]));
  await attempt("length-negative", () => s.importKey("raw", raw, { name: "HMAC", hash: "SHA-256", length: -1 }, false, ["sign"]));
  await attempt("length-zero", () => s.importKey("raw", raw, { name: "HMAC", hash: "SHA-256", length: 0 }, false, ["encrypt"]));
  await attempt("usage-encrypt", () => s.importKey("raw", raw, hmac, false, ["sign", "encrypt"]));
  await attempt("usage-encrypt-empty", () => s.importKey("raw", new Uint8Array(0), hmac, false, ["encrypt"]));
  await attempt("empty-key", () => s.importKey("raw", new Uint8Array(0), hmac, false, ["sign"]));
  await attempt("length-past", () => s.importKey("raw", new Uint8Array(4), { name: "HMAC", hash: "SHA-256", length: 33 }, false, ["sign"]));
  await attempt("length-short", () => s.importKey("raw", new Uint8Array(4), { name: "HMAC", hash: "SHA-256", length: 24 }, false, ["sign"]));
  await attempt("length-exact", () => s.importKey("raw", new Uint8Array(4), { name: "HMAC", hash: "SHA-256", length: 32 }, false, ["sign"]));
  await attempt("no-usage", () => s.importKey("raw", raw, hmac, false, []));
  await attempt("pkcs8", () => s.importKey("pkcs8", raw, hmac, false, ["sign"]));
  await attempt("jwk-from-bytes", () => s.importKey("jwk", raw as any, hmac, false, ["sign"]));

  const signer = await s.importKey("raw", raw, hmac, false, ["sign"]);
  const verifier = await s.importKey("raw", raw, hmac, false, ["verify"]);
  const aes = await s.importKey("raw", new Uint8Array(16), "AES-GCM", false, ["encrypt", "decrypt"]);
  const data = new Uint8Array([1, 2, 3]);
  const sig = await s.sign("HMAC", signer, data);
  await attempt("sign-good", () => s.sign("HMAC", signer, data));
  await attempt("verify-good", () => s.verify("HMAC", verifier, sig, data));
  await attempt("verify-other-data", () => s.verify("HMAC", verifier, sig, new Uint8Array([1, 2])));
  await attempt("verify-long", () => s.verify("HMAC", verifier, new Uint8Array(33), data));
  await attempt("sign-with-verifier", () => s.sign("HMAC", verifier, data));
  await attempt("verify-with-signer", () => s.verify("HMAC", signer, sig, data));
  await attempt("sign-with-aes", () => s.sign("HMAC", aes, data));
  await attempt("encrypt-with-hmac", () => s.encrypt({ name: "AES-GCM", iv: new Uint8Array(12) }, signer, data));
  await attempt("sign-unknown-alg", () => s.sign("HMAC-X", signer, data));
  await attempt("sign-aes-name", () => s.sign("AES-GCM", signer, data));
  await attempt("sign-no-name", () => s.sign({} as any, signer, data));
  await attempt("sign-not-a-key", () => s.sign("HMAC", {} as any, data));
  await attempt("sign-data-string", () => s.sign("HMAC", signer, "abc" as any));
  await attempt("verify-sig-number", () => s.verify("HMAC", verifier, 3 as any, data));
  await attempt("verify-data-missing", () => s.verify("HMAC", verifier, sig, undefined as any));
}
main();

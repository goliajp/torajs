// The AES-GCM key operations reject instead of throwing. importKey: a
// usage AES-GCM does not take is a SyntaxError (before the length
// check), a key that is not 128, 192 or 256 bits a DataError, no usage
// a SyntaxError, a usage or format outside the enumerations a
// TypeError, a format AES-GCM does not import from bytes a
// NotSupportedError, and the algorithm is normalized before the key
// data is checked against the format (bun 1.4.4 checks the data first;
// the expected output is the specification's). encrypt / decrypt: a missing IV or a key that is
// not a CryptoKey a TypeError, a key without the usage an
// InvalidAccessError, a tag length outside the list, an empty IV, a
// changed ciphertext or one shorter than its tag an OperationError.
async function attempt(label: string, run: () => Promise<any>): Promise<void> {
  let p: Promise<any>;
  try {
    p = run();
  } catch (e) {
    console.log(label, "threw synchronously");
    return;
  }
  try {
    await p;
    console.log(label, "resolved");
  } catch (e: any) {
    console.log(label, e instanceof Error, e.name);
  }
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const raw = new Uint8Array(16);
  await attempt("short", () => s.importKey("raw", new Uint8Array(15), "AES-GCM", false, ["encrypt"]));
  await attempt("long", () => s.importKey("raw", new Uint8Array(33), "AES-GCM", false, ["encrypt"]));
  await attempt("sign", () => s.importKey("raw", raw, "AES-GCM", false, ["sign"]));
  await attempt("sign-short", () => s.importKey("raw", new Uint8Array(15), "AES-GCM", false, ["sign"]));
  await attempt("no-usage", () => s.importKey("raw", raw, "AES-GCM", false, []));
  await attempt("bad-usage", () => s.importKey("raw", raw, "AES-GCM", false, ["nope"]));
  await attempt("usage-string", () => s.importKey("raw", raw, "AES-GCM", false, "encrypt" as any));
  await attempt("bad-format", () => s.importKey("bogus" as any, raw, "AES-GCM", false, ["encrypt"]));
  await attempt("unknown-alg", () => s.importKey("raw", raw, "AES-XYZ", false, ["encrypt"]));
  await attempt("no-name", () => s.importKey("raw", raw, {} as any, false, ["encrypt"]));
  await attempt("raw-from-object", () => s.importKey("raw", {} as any, "AES-GCM", false, ["encrypt"]));
  await attempt("raw-from-number", () => s.importKey("raw", 3 as any, "AES-GCM", false, ["encrypt"]));
  // the algorithm is normalized before the key data is checked against the format
  await attempt("raw-from-object-unknown-alg", () => s.importKey("raw", {} as any, "AES-XYZ", false, ["encrypt"]));

  const enc = await s.importKey("raw", raw, "AES-GCM", false, ["encrypt"]);
  const both = await s.importKey("raw", raw, "AES-GCM", false, ["encrypt", "decrypt"]);
  const iv = new Uint8Array(12);
  const data = new Uint8Array([1, 2, 3]);
  await attempt("no-iv", () => s.encrypt({ name: "AES-GCM" } as any, enc, data));
  await attempt("string-alg", () => s.encrypt("AES-GCM" as any, enc, data));
  await attempt("iv-number", () => s.encrypt({ name: "AES-GCM", iv: 3 } as any, enc, data));
  await attempt("aad-string", () => s.encrypt({ name: "AES-GCM", iv, additionalData: "x" } as any, enc, data));
  await attempt("not-a-key", () => s.encrypt({ name: "AES-GCM", iv }, {} as any, data));
  await attempt("data-string", () => s.encrypt({ name: "AES-GCM", iv }, enc, "abc" as any));
  await attempt("tag-100", () => s.encrypt({ name: "AES-GCM", iv, tagLength: 100 }, enc, data));
  await attempt("tag-0", () => s.encrypt({ name: "AES-GCM", iv, tagLength: 0 }, enc, data));
  await attempt("tag-nan", () => s.encrypt({ name: "AES-GCM", iv, tagLength: NaN }, enc, data));
  await attempt("empty-iv", () => s.encrypt({ name: "AES-GCM", iv: new Uint8Array(0) }, enc, data));
  await attempt("no-decrypt", () => s.decrypt({ name: "AES-GCM", iv }, enc, new Uint8Array(20)));
  await attempt("unknown-op-alg", () => s.encrypt({ name: "AES-XYZ", iv }, enc, data));

  const ct = new Uint8Array(await s.encrypt({ name: "AES-GCM", iv }, both, data));
  console.log("ct", ct.length);
  await attempt("good", () => s.decrypt({ name: "AES-GCM", iv }, both, ct));
  const bad = ct.slice();
  bad[0] ^= 1;
  await attempt("tampered", () => s.decrypt({ name: "AES-GCM", iv }, both, bad));
  await attempt("too-short", () => s.decrypt({ name: "AES-GCM", iv }, both, ct.slice(0, 15)));
  await attempt("other-iv", () => s.decrypt({ name: "AES-GCM", iv: new Uint8Array(12).fill(1) }, both, ct));
  await attempt("tag-mismatch-len", () => s.decrypt({ name: "AES-GCM", iv, tagLength: 96 }, both, ct));
}
main();

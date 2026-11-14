// crypto.subtle.exportKey (Web Crypto §14.3.10) for AES-GCM and HMAC
// keys: raw answers a new ArrayBuffer of the key bytes each time, jwk an
// oct JsonWebKey (alg from the key length or the hash, ext, k in
// base64url, key_ops the key's usages) with its members in dictionary
// order. A key that is not extractable is an InvalidAccessError before a
// format a secret key does not export (spki, pkcs8) is a
// NotSupportedError; a format that is no KeyFormat or a key that is no
// CryptoKey a TypeError. Every error is a rejection. A generated key
// exports and imports back to a key that decrypts what it encrypted.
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
    if (v instanceof ArrayBuffer) {
      console.log(label, "buffer", new Uint8Array(v).join(","));
    } else {
      console.log(label, "resolved", JSON.stringify(v));
    }
  } catch (e: any) {
    console.log(label, e instanceof Error, e.name);
  }
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const g = "AES-GCM";
  const bytes = new Uint8Array(16).map((_: number, i: number) => i);
  const aes = await s.importKey("raw", bytes, g, true, ["decrypt", "encrypt"]);
  await attempt("aes-raw", () => s.exportKey("raw", aes));
  await attempt("aes-jwk", () => s.exportKey("jwk", aes));
  const a24 = await s.importKey("jwk", { kty: "oct", k: "AAECAwQFBgcICQoLDA0ODxAREhMUFRYX" }, g, true, ["wrapKey"]);
  await attempt("aes192-jwk", () => s.exportKey("jwk", a24));
  const a32 = await s.importKey("raw", new Uint8Array(32).fill(255), g, true, ["encrypt"]);
  await attempt("aes256-jwk", () => s.exportKey("jwk", a32));
  const h = await s.importKey("raw", new Uint8Array([1, 2, 3, 4, 5]), { name: "HMAC", hash: "SHA-384" }, true, ["verify", "sign"]);
  await attempt("hmac-raw", () => s.exportKey("raw", h));
  await attempt("hmac-jwk", () => s.exportKey("jwk", h));
  const h256 = await s.importKey("raw", new Uint8Array(32), { name: "HMAC", hash: "SHA-256" }, true, ["sign"]);
  await attempt("hmac256-jwk", () => s.exportKey("jwk", h256));
  const h512 = await s.importKey("raw", new Uint8Array([250, 251]), { name: "HMAC", hash: "SHA-512" }, true, ["verify"]);
  await attempt("hmac512-jwk", () => s.exportKey("jwk", h512));

  const fixed = await s.importKey("raw", bytes, g, false, ["encrypt"]);
  await attempt("not-extractable-raw", () => s.exportKey("raw", fixed));
  await attempt("not-extractable-jwk", () => s.exportKey("jwk", fixed));
  await attempt("not-extractable-pkcs8", () => s.exportKey("pkcs8", fixed));
  await attempt("spki", () => s.exportKey("spki", aes));
  await attempt("pkcs8-hmac", () => s.exportKey("pkcs8", h));
  await attempt("bogus-format", () => s.exportKey("bogus" as any, aes));
  await attempt("not-a-key", () => s.exportKey("raw", {} as any));

  const j: any = await s.exportKey("jwk", aes);
  console.log(Object.keys(j).join(","), Array.isArray(j.key_ops), j.key_ops !== aes.usages);
  // the export reads the key's own usages, not the array the getter hands out
  (aes.usages as any).push("x");
  const j2: any = await s.exportKey("jwk", aes);
  console.log("usages-pushed", JSON.stringify(j2.key_ops), aes.usages.length);
  const b1 = await s.exportKey("raw", aes);
  const b2 = await s.exportKey("raw", aes);
  console.log(b1 === b2, b1 instanceof ArrayBuffer);

  const gen = await s.generateKey({ name: g, length: 256 }, true, ["encrypt", "decrypt"]);
  const raw = (await s.exportKey("raw", gen)) as ArrayBuffer;
  const jwk: any = await s.exportKey("jwk", gen);
  console.log(raw.byteLength, jwk.alg, jwk.k.length, JSON.stringify(jwk.key_ops), jwk.ext, jwk.kty);
  const back = await s.importKey("jwk", jwk, g, false, ["decrypt"]);
  const iv = new Uint8Array(12);
  const ct = await s.encrypt({ name: g, iv }, gen, new Uint8Array([4, 5, 6]));
  console.log(new Uint8Array(await s.decrypt({ name: g, iv }, back, ct)).join(","));
  const genH = await s.generateKey({ name: "HMAC", hash: "SHA-512" }, true, ["sign", "verify"]);
  const hj: any = await s.exportKey("jwk", genH);
  console.log(hj.alg, hj.k.length, ((await s.exportKey("raw", genH)) as ArrayBuffer).byteLength);
}
main();

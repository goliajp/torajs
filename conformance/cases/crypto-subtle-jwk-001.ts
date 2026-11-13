// crypto.subtle.importKey in the jwk format (Web Crypto §14.3.9) for an
// oct JsonWebKey: AES-GCM (§29.4 Import Key) at 128, 192 and 256 bits,
// with or without alg, use, key_ops and ext, and HMAC (§31.6 Import Key)
// under each hash. k is base64url with every trailing "=" omitted (RFC
// 7515 §2, the encoding RFC 7517 §6.4.1 names for k), so a padded k is a
// DataError; bun 1.4.4 accepts the padding of a whole last quantum, so
// that line of the expected output is the RFC's, not bun's. The key a
// JWK gives does what the same bytes imported raw do.
function show(label: string, k: any): void {
  console.log(label, k.type, k.extractable, JSON.stringify(k.algorithm), JSON.stringify(k.usages));
}

function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const k16 = "AAECAwQFBgcICQoLDA0ODw";
  const k24 = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYX";
  const k32 = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
  const g = "AES-GCM";
  show("aes128", await s.importKey("jwk", { kty: "oct", k: k16 }, g, true, ["encrypt"]));
  show("aes192", await s.importKey("jwk", { kty: "oct", k: k24, alg: "A192GCM" }, "aes-gcm", true, ["encrypt"]));
  show(
    "aes256",
    await s.importKey(
      "jwk",
      { kty: "oct", k: k32, alg: "A256GCM", ext: true, use: "enc", key_ops: ["encrypt", "decrypt"] },
      { name: g },
      false,
      ["decrypt"],
    ),
  );
  await s.importKey("jwk", { kty: "oct", k: k16 + "==" }, g, true, ["encrypt"]).then(
    (k: any) => show("aes-padded", k),
    (e: any) => console.log("aes-padded", e instanceof Error, e.name),
  );
  show("aes-ext-false", await s.importKey("jwk", { kty: "oct", k: k16, ext: false }, g, false, ["encrypt"]));
  show("aes-use-enc-wrap", await s.importKey("jwk", { kty: "oct", k: k16, use: "enc" }, g, true, ["wrapKey"]));

  const iv = new Uint8Array(12);
  const plain = new Uint8Array([7, 8, 9]);
  for (const [k, n] of [
    [k16, 16],
    [k24, 24],
    [k32, 32],
  ] as [string, number][]) {
    const bytes = new Uint8Array(n).map((_: number, i: number) => i);
    const fromJwk = await s.importKey("jwk", { kty: "oct", k }, g, false, ["encrypt", "decrypt"]);
    const fromRaw = await s.importKey("raw", bytes, g, false, ["encrypt"]);
    const c1 = await s.encrypt({ name: g, iv }, fromJwk, plain);
    const c2 = await s.encrypt({ name: g, iv }, fromRaw, plain);
    console.log(n, hex(c1) === hex(c2), hex(await s.decrypt({ name: g, iv }, fromJwk, c1)));
  }

  const hmacs: [string, string][] = [
    ["SHA-256", "HS256"],
    ["SHA-384", "HS384"],
    ["SHA-512", "HS512"],
  ];
  for (const [hash, alg] of hmacs) {
    const h = { name: "HMAC", hash };
    const fromJwk = await s.importKey("jwk", { kty: "oct", k: k32, alg, use: "sig" }, h, true, ["sign", "verify"]);
    show(alg, fromJwk);
    const fromRaw = await s.importKey("raw", new Uint8Array(32).map((_: number, i: number) => i), h, true, ["sign"]);
    const s1 = await s.sign("HMAC", fromJwk, plain);
    const s2 = await s.sign("HMAC", fromRaw, plain);
    console.log(alg, hex(s1) === hex(s2), await s.verify("HMAC", fromJwk, s2, plain));
  }
  show("hmac-length", await s.importKey("jwk", { kty: "oct", k: k32 }, { name: "HMAC", hash: "SHA-256", length: 256 }, true, ["sign"]));
  show("hmac-key-ops", await s.importKey("jwk", { kty: "oct", k: k16, key_ops: ["verify", "sign"] }, { name: "hmac", hash: "sha-256" }, true, ["verify"]));
}
main();

// crypto.subtle.generateKey (Web Crypto §14.3.6) makes a new secret
// CryptoKey: AES-GCM (§29.4 Generate Key) at 128, 192 and 256 bits, HMAC
// (§31.6 Generate Key) with the hash's block size as the default length
// or the length member. The algorithm name and the hash name match ASCII
// case-insensitively, the usages are each kept once in KeyUsage order,
// and every key is a fresh random one: only its shape and what it does
// are printed, never its bytes.
function show(label: string, k: any): void {
  console.log(
    label,
    k.type,
    k.extractable,
    JSON.stringify(k.algorithm),
    JSON.stringify(k.usages),
    Object.prototype.toString.call(k),
  );
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const p = s.generateKey({ name: "AES-GCM", length: 128 }, true, ["encrypt"]);
  console.log(p instanceof Promise);
  show("aes128", await p);
  show("aes192", await s.generateKey({ name: "aes-gcm", length: 192 }, false, ["decrypt", "encrypt", "decrypt"]));
  show("aes256", await s.generateKey({ name: "Aes-Gcm", length: 256 }, true, ["unwrapKey", "wrapKey", "encrypt"]));
  show("aes-length-string", await s.generateKey({ name: "AES-GCM", length: "128" } as any, true, ["encrypt"]));
  show("aes-length-fraction", await s.generateKey({ name: "AES-GCM", length: 256.9 }, 1 as any, ["encrypt"]));

  const k = await s.generateKey({ name: "AES-GCM", length: 256 }, true, ["encrypt", "decrypt"]);
  console.log(k.algorithm === k.algorithm, k.usages === k.usages);
  const other = await s.generateKey({ name: "AES-GCM", length: 256 }, true, ["encrypt", "decrypt"]);
  const iv = new Uint8Array(12);
  const plain = new Uint8Array([1, 2, 3]);
  const ct = new Uint8Array(await s.encrypt({ name: "AES-GCM", iv }, k, plain));
  const ct2 = new Uint8Array(await s.encrypt({ name: "AES-GCM", iv }, other, plain));
  console.log(ct.byteLength, ct.join(",") !== ct2.join(","));
  console.log(new Uint8Array(await s.decrypt({ name: "AES-GCM", iv }, k, ct)).join(","));
  try {
    await s.decrypt({ name: "AES-GCM", iv }, other, ct);
    console.log("decrypted under another key");
  } catch (e: any) {
    console.log(e.name);
  }

  show("hmac256", await s.generateKey({ name: "HMAC", hash: "SHA-256" }, true, ["sign", "verify"]));
  show("hmac384", await s.generateKey({ name: "hmac", hash: { name: "sha-384" } }, false, ["verify", "sign"]));
  show("hmac512", await s.generateKey({ name: "HMAC", hash: "SHA-512" }, true, ["sign"]));
  show("hmac-length", await s.generateKey({ name: "HMAC", hash: "SHA-256", length: 128 }, true, ["verify"]));
  for (const hash of ["SHA-256", "SHA-384", "SHA-512"]) {
    const h = await s.generateKey({ name: "HMAC", hash }, true, ["sign", "verify"]);
    const data = new Uint8Array([7, 8, 9]);
    const sig = await s.sign("HMAC", h, data);
    console.log(hash, sig.byteLength, await s.verify("HMAC", h, sig, data), await s.verify("HMAC", h, sig, plain));
  }
  // a key longer than one getRandomValues call fills (65536 bytes) is
  // still random throughout
  const long = await s.generateKey({ name: "HMAC", hash: "SHA-256", length: 524296 }, true, ["sign"]);
  const longRaw = new Uint8Array((await s.exportKey("raw", long)) as ArrayBuffer);
  console.log("hmac-long", longRaw.byteLength === 65537, longRaw.some((b: number) => b !== 0));
}
main();

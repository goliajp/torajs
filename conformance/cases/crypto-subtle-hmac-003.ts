// The order of the HMAC sign / verify steps (WebIDL, Web Crypto §14.3.3,
// §14.3.4): data that is no BufferSource rejects before the algorithm's
// name is read; the algorithm is normalized (step 2) before the data is
// copied (step 4 of sign, steps 4 and 5 of verify), so a name getter
// that changes the data or the signature changes what is signed and
// verified.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const key = await s.importKey("raw", new Uint8Array(16).fill(7), { name: "HMAC", hash: "SHA-256" }, false, [
    "sign",
    "verify",
  ]);
  const before = hex(await s.sign("HMAC", key, new Uint8Array([1, 2, 3])));
  const after = hex(await s.sign("HMAC", key, new Uint8Array([9, 2, 3])));

  const seen: string[] = [];
  const data = new Uint8Array([1, 2, 3]);
  const alg: any = {
    get name() {
      seen.push("name");
      data[0] = 9;
      return "HMAC";
    },
  };
  const signed = hex(await s.sign(alg, key, data));
  console.log(seen.length > 0, signed === after, signed === before);

  seen.length = 0;
  try {
    await s.sign(alg, key, "abc" as any);
    console.log("resolved");
  } catch (e: any) {
    console.log(e.name, seen.length);
  }

  const sig = new Uint8Array(await s.sign("HMAC", key, new Uint8Array([4, 5, 6])));
  const spoiler: any = {
    get name() {
      sig[0] ^= 1;
      return "HMAC";
    },
  };
  console.log(await s.verify(spoiler, key, sig, new Uint8Array([4, 5, 6])));
  console.log(await s.verify("HMAC", key, sig, new Uint8Array([4, 5, 6])));
}
main();

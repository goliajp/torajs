// The order of the AES-GCM conversions (WebIDL, Web Crypto §14.3.1 and
// §18.4): the data is copied before the algorithm is read, so a getter
// that changes it afterwards changes nothing; a data argument that is no
// BufferSource rejects before any getter runs; the dictionary's members
// are read after its name, in the order additionalData, iv, tagLength.
// bun 1.4.4 encrypts the data as the iv getter left it; the expected
// output is the specification's.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

async function main(): Promise<void> {
  const s = crypto.subtle;
  const key = await s.importKey("raw", new Uint8Array(16), "AES-GCM", false, ["encrypt"]);
  const iv = new Uint8Array(12);
  const plain = hex(await s.encrypt({ name: "AES-GCM", iv }, key, new Uint8Array([1, 2, 3])));

  const data = new Uint8Array([1, 2, 3]);
  const seen: string[] = [];
  const alg: any = {
    get name() {
      seen.push("name");
      return "AES-GCM";
    },
    get additionalData() {
      seen.push("additionalData");
      return undefined;
    },
    get iv() {
      seen.push("iv");
      data[0] = 9;
      return iv;
    },
    get tagLength() {
      seen.push("tagLength");
      return undefined;
    },
  };
  const out = hex(await s.encrypt(alg, key, data));
  console.log(out === plain, data[0]);
  console.log(seen.includes("additionalData"), seen.indexOf("iv") < seen.indexOf("tagLength"));
  console.log(seen.indexOf("name") < seen.indexOf("additionalData"), seen.indexOf("additionalData") < seen.indexOf("iv"));

  seen.length = 0;
  try {
    await s.encrypt(alg, key, "abc" as any);
    console.log("resolved");
  } catch (e: any) {
    console.log(e.name, seen.length);
  }

  // the key bytes are copied too: changing them after importKey changes nothing
  const raw = new Uint8Array(16);
  const k2 = await s.importKey("raw", raw, "AES-GCM", false, ["encrypt"]);
  raw[0] = 1;
  console.log(hex(await s.encrypt({ name: "AES-GCM", iv }, k2, new Uint8Array([1, 2, 3]))) === plain);
  // a lower-case name normalizes to the registered one
  const k3 = await s.importKey("raw", new Uint8Array(16), "aes-gcm", false, ["encrypt"]);
  console.log(k3.algorithm.name);
}
main();

// crypto.subtle.importKey("raw") with HMAC, sign and verify (Web Crypto
// §14.3.3, §14.3.4, §14.3.9, §31) over RFC 4231 test cases 1-4, 6 and 7
// for SHA-256, SHA-384 and SHA-512; a changed or shortened signature
// does not verify. bun 1.4.4 rejects the length member 25 with a
// NotSupportedError (it takes only whole bytes); §31.6.4 Import Key
// takes any length past the data's length minus eight bits and not past
// its length, and keeps the data's first length bits, so the last three
// lines of the expected output are the specification's.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

function filled(b: number, n: number): Uint8Array {
  return new Uint8Array(n).fill(b);
}

function counting(n: number): Uint8Array {
  const out = new Uint8Array(n);
  for (let i = 0; i < n; i++) {
    out[i] = i + 1;
  }
  return out;
}

type Case = {
  label: string;
  key: Uint8Array;
  data: Uint8Array;
};

const text = new TextEncoder();
const CASES: Case[] = [
  { label: "tc1", key: filled(0x0b, 20), data: text.encode("Hi There") },
  { label: "tc2", key: text.encode("Jefe"), data: text.encode("what do ya want for nothing?") },
  { label: "tc3", key: filled(0xaa, 20), data: filled(0xdd, 50) },
  { label: "tc4", key: counting(25), data: filled(0xcd, 50) },
  { label: "tc6", key: filled(0xaa, 131), data: text.encode("Test Using Larger Than Block-Size Key - Hash Key First") },
  {
    label: "tc7",
    key: filled(0xaa, 131),
    data: text.encode(
      "This is a test using a larger than block-size key and a larger than block-size data. The key needs to be hashed before being used by the HMAC algorithm.",
    ),
  },
];

async function main(): Promise<void> {
  const s = crypto.subtle;
  for (const hash of ["SHA-256", "SHA-384", "SHA-512"]) {
    for (const c of CASES) {
      const k = await s.importKey("raw", c.key, { name: "HMAC", hash }, false, ["sign", "verify"]);
      const sig = await s.sign("HMAC", k, c.data);
      console.log(hash, c.label, sig instanceof ArrayBuffer, sig.byteLength);
      console.log(hex(sig));
      const ok = await s.verify("HMAC", k, sig, c.data);
      const bad = new Uint8Array(sig);
      bad[bad.length - 1] ^= 1;
      const changed = await s.verify({ name: "hmac" }, k, bad, c.data);
      const shortened = await s.verify("HMAC", k, new Uint8Array(sig).slice(0, 16), c.data);
      const empty = await s.verify("HMAC", k, new Uint8Array(0), c.data);
      console.log(ok, changed, shortened, empty);
    }
  }

  const k = await s.importKey("raw", text.encode("Jefe"), { name: "hmac", hash: { name: "sha-384" } }, true, [
    "verify",
    "sign",
    "sign",
  ]);
  console.log(Object.prototype.toString.call(k), k.type, k.extractable);
  const alg: any = k.algorithm;
  console.log(alg.name, alg.hash.name, alg.length, alg === k.algorithm, k.usages === k.usages);
  console.log(k.usages.join(","));
  // a length within the key data's last byte
  const k2 = await s.importKey("raw", new Uint8Array(4), { name: "HMAC", hash: "SHA-512", length: 25 }, false, ["sign"]);
  const alg2: any = k2.algorithm;
  console.log(alg2.hash.name, alg2.length, k2.usages.join(","));
  // a view's bytes, not its buffer's
  const whole = new Uint8Array([9, 1, 2, 3, 9]);
  const view = new DataView(whole.buffer, 1, 3);
  const a = hex(await s.sign("HMAC", k2, view));
  const b = hex(await s.sign("HMAC", k2, new Uint8Array([1, 2, 3])));
  console.log(a === b, a.length);
  // a length that ends inside the last byte keeps only that many bits of it
  const d = new Uint8Array([1]);
  const cut = await s.importKey("raw", new Uint8Array([255, 255, 255, 255]), { name: "HMAC", hash: "SHA-256", length: 26 }, false, ["sign"]);
  const low = await s.importKey("raw", new Uint8Array([255, 255, 255, 192]), { name: "HMAC", hash: "SHA-256", length: 26 }, false, ["sign"]);
  const whole4 = await s.importKey("raw", new Uint8Array([255, 255, 255, 192]), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const m1 = hex(await s.sign("HMAC", cut, d));
  const m2 = hex(await s.sign("HMAC", low, d));
  const m3 = hex(await s.sign("HMAC", whole4, d));
  console.log(m1 === m2, m2 === m3);
}
main();

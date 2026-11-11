// crypto.subtle.importKey("raw") and AES-GCM encrypt / decrypt (Web
// Crypto §14.3.1, §14.3.2, §14.3.9, §29.4) over the McGrew-Viega test
// cases NIST publishes for SP 800-38D: AES-128 (cases 2 and 4), a
// 60-byte IV (case 6) and AES-256 (case 16); a shorter tag is the
// leading bytes of the full one.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

function bytes(h: string): Uint8Array {
  const out = new Uint8Array(h.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(h.slice(2 * i, 2 * i + 2), 16);
  }
  return out;
}

const P4 =
  "d9313225f88406e5a55909c5aff5269a86a7a9531534f7da2e4c303d8a318a721c3c0c95956809532fcf0e2449a6b525b16aedf5aa0de657ba637b39";
const A4 = "feedfacedeadbeeffeedfacedeadbeefabaddad2";
const K4 = "feffe9928665731c6d6a8f9467308308";

async function seal(label: string, key: string, iv: string, aad: string, pt: string, tagLength?: number): Promise<void> {
  const k = await crypto.subtle.importKey("raw", bytes(key), "AES-GCM", false, ["encrypt", "decrypt"]);
  const params: any = { name: "AES-GCM", iv: bytes(iv) };
  if (aad.length > 0) params.additionalData = bytes(aad);
  if (tagLength !== undefined) params.tagLength = tagLength;
  const ct = await crypto.subtle.encrypt(params, k, bytes(pt));
  console.log(label, ct instanceof ArrayBuffer, ct.byteLength);
  console.log(hex(ct));
  const back = await crypto.subtle.decrypt(params, k, ct);
  console.log(label, hex(back) === pt);
}

async function main(): Promise<void> {
  await seal("tc2", "00000000000000000000000000000000", "000000000000000000000000", "", "00000000000000000000000000000000");
  await seal("tc4", K4, "cafebabefacedbaddecaf888", A4, P4);
  await seal(
    "tc6",
    K4,
    "9313225df88406e555909c5aff5269aa6a7a9538534f7da1e4c303d2a318a728c3c0c95156809539fcf0e2429a6b525416aedbf5a0de6a57a637b39b",
    A4,
    P4,
  );
  await seal("tc16", K4 + K4, "cafebabefacedbaddecaf888", A4, P4);
  for (const t of [96, 104, 112, 120, 128]) {
    await seal("tc4/" + t, K4, "cafebabefacedbaddecaf888", A4, P4, t);
  }
  // an empty plaintext still carries its tag
  await seal("tc1", "00000000000000000000000000000000", "000000000000000000000000", "", "");

  const k = await crypto.subtle.importKey("raw", bytes(K4), { name: "aes-gcm" }, true, ["decrypt", "encrypt", "encrypt"]);
  console.log(k instanceof Object, Object.prototype.toString.call(k));
  console.log(k.type, k.extractable, k.algorithm.name, k.algorithm.length);
  console.log(k.algorithm === k.algorithm, k.usages === k.usages);
  // the usages in the order KeyUsage lists them, each once
  console.log(k.usages.join(","));
  try {
    new (k as any).constructor();
    console.log("constructed");
  } catch (e: any) {
    console.log(e instanceof TypeError);
  }
  const k2 = await crypto.subtle.importKey("raw", new Uint8Array(24).buffer, "AES-GCM", false, ["encrypt"]);
  console.log(k2.extractable, k2.algorithm.length, k2.usages.join(","));
}
main();

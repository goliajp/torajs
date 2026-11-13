// crypto.subtle.generateKey rejects instead of throwing (§14.3.6). The
// WebIDL conversions come first: usages that are no sequence, or hold a
// value that is no KeyUsage, a TypeError. Then normalization (§18.4): a
// missing name or a missing required member (AES-GCM's length, HMAC's
// hash) or a length outside its [EnforceRange] type a TypeError, a name
// or hash that is not registered a NotSupportedError. Then Generate Key
// (§29.4, §31.6): a usage the algorithm does not allow a SyntaxError
// before an AES length other than 128, 192 or 256 or a zero HMAC length
// is an OperationError; no usage at all is a SyntaxError last.
// bun 1.4.4 answers an HMAC length of 100 with an OperationError; §31.6
// Generate Key takes any non-zero length ("generate a key of length
// length bits"), so that line of the expected output is the
// specification's: a key of 100 bits.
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
  const aes = (length: any) => ({ name: "AES-GCM", length });
  await attempt("aes-len-100", () => s.generateKey(aes(100), true, ["encrypt"]));
  await attempt("aes-len-100-sign", () => s.generateKey(aes(100), true, ["sign"]));
  await attempt("aes-no-len", () => s.generateKey({ name: "AES-GCM" } as any, true, ["encrypt"]));
  await attempt("aes-string", () => s.generateKey("AES-GCM" as any, true, ["encrypt"]));
  await attempt("aes-len-negative", () => s.generateKey(aes(-1), true, ["encrypt"]));
  await attempt("aes-len-70000", () => s.generateKey(aes(70000), true, ["encrypt"]));
  await attempt("aes-len-nan", () => s.generateKey(aes(NaN), true, ["encrypt"]));
  await attempt("aes-empty", () => s.generateKey(aes(128), true, []));
  await attempt("aes-empty-bad-len", () => s.generateKey(aes(1), true, []));
  await attempt("aes-sign", () => s.generateKey(aes(128), true, ["encrypt", "sign"]));
  await attempt("aes-bogus-usage", () => s.generateKey(aes(128), true, ["bogus"] as any));
  await attempt("aes-bogus-before-name", () => s.generateKey({ name: "AES-XYZ" } as any, true, ["bogus"] as any));
  await attempt("usages-null", () => s.generateKey(aes(128), true, null as any));
  await attempt("usages-string", () => s.generateKey(aes(128), true, "encrypt" as any));
  await attempt("unknown-name", () => s.generateKey({ name: "AES-XYZ", length: 128 } as any, true, ["encrypt"]));
  await attempt("no-name", () => s.generateKey({ length: 128 } as any, true, ["encrypt"]));
  await attempt("alg-null", () => s.generateKey(null as any, true, ["encrypt"]));
  await attempt("hmac-len-zero", () => s.generateKey({ name: "HMAC", hash: "SHA-256", length: 0 }, true, ["sign"]));
  await attempt("hmac-len-zero-encrypt", () => s.generateKey({ name: "HMAC", hash: "SHA-256", length: 0 }, true, ["encrypt"]));
  await attempt("hmac-no-hash", () => s.generateKey({ name: "HMAC" } as any, true, ["sign"]));
  await attempt("hmac-bad-hash", () => s.generateKey({ name: "HMAC", hash: "SHA-999" }, true, ["sign"]));
  await attempt("hmac-string", () => s.generateKey("HMAC" as any, true, ["sign"]));
  await attempt("hmac-encrypt", () => s.generateKey({ name: "HMAC", hash: "SHA-256" }, true, ["encrypt"]));
  await attempt("hmac-empty", () => s.generateKey({ name: "HMAC", hash: "SHA-256" }, true, []));
  await attempt("hmac-len-negative", () => s.generateKey({ name: "HMAC", hash: "SHA-256", length: -5 }, true, ["sign"]));
  await attempt("hmac-len-100", () => s.generateKey({ name: "HMAC", hash: "SHA-256", length: 100 }, true, ["sign"]));
  const seen: string[] = [];
  const alg: any = {
    get name() {
      seen.push("name");
      return "AES-GCM";
    },
    get length() {
      seen.push("length");
      return 128;
    },
  };
  await attempt("getters", () => s.generateKey(alg, true, ["encrypt"]));
  console.log(seen.join(","));
}
main();

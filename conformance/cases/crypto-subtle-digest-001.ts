// crypto.subtle.digest (Web Crypto §14.3.5) answers a promise of an
// ArrayBuffer holding the hash; FIPS 180-4 vectors for the empty string
// and "abc" under SHA-256, SHA-384 and SHA-512.
function hex(buf: ArrayBuffer): string {
  return Array.from(new Uint8Array(buf))
    .map((b: number) => b.toString(16).padStart(2, "0"))
    .join("");
}

async function main(): Promise<void> {
  const abc = new TextEncoder().encode("abc");
  const empty = new Uint8Array(0);
  for (const alg of ["SHA-256", "SHA-384", "SHA-512"]) {
    const d = await crypto.subtle.digest(alg, abc);
    console.log(alg, d instanceof ArrayBuffer, d.byteLength);
    console.log(hex(d));
    console.log(hex(await crypto.subtle.digest(alg, empty)));
  }
  // the algorithm as a dictionary, its name matched without regard to ASCII case
  console.log(hex(await crypto.subtle.digest({ name: "sha-256" }, abc)));
  console.log(hex(await crypto.subtle.digest("Sha-512", abc)).slice(0, 16));
  console.log(typeof crypto.subtle, crypto.subtle === crypto.subtle);
}
main();

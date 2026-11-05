// A program that reads crypto only through globalThis still gets the
// object, and a parameter named crypto does not hide the global
// object's property from a globalThis read.
function viaParam(crypto: number): string {
  return typeof globalThis.crypto.randomUUID() + crypto;
}
console.log(viaParam(1));
console.log("crypto" in globalThis, "randomUUID" in globalThis.crypto);

// The crypto object is a property of the global object: read through
// globalThis it is the same object the bare name reads.
console.log(typeof globalThis.crypto);
const id = globalThis.crypto.randomUUID();
console.log(typeof id, id.length);
console.log(/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/.test(id));
console.log("crypto" in globalThis);
console.log(globalThis.crypto === crypto);
const bytes = globalThis.crypto.getRandomValues(new Uint8Array(8));
console.log(bytes.length);

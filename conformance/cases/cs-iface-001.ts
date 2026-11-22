// The IDL face of CompressionStream: typeof, the global property, the
// prototype's enumerable members in IDL order, @@toStringTag, length and
// name, the brand check, a call without new, structuredClone, and the
// readable side's identity and lock.
console.log(typeof CompressionStream, CompressionStream.name, CompressionStream.length);
console.log(
  globalThis.CompressionStream === CompressionStream,
  "CompressionStream" in globalThis,
  typeof globalThis.CompressionStream,
);
console.log(Object.keys(CompressionStream.prototype).join(","));
console.log(Object.prototype.toString.call(new CompressionStream("gzip")));
for (const n of ["readable", "writable"]) {
  const d: any = Object.getOwnPropertyDescriptor(CompressionStream.prototype, n);
  console.log(n, typeof d.get, d.set, d.enumerable, d.configurable);
  try {
    d.get.call({});
    console.log("brand ok");
  } catch (e: any) {
    console.log("brand", e.constructor.name);
  }
}
try {
  (CompressionStream as any)("gzip");
  console.log("call ok");
} catch (e: any) {
  console.log("call", e.constructor.name);
}
try {
  structuredClone(new CompressionStream("deflate"));
  console.log("clone ok");
} catch (e: any) {
  console.log("clone", e.name);
}
const t = new CompressionStream("deflate-raw");
console.log("same", t.readable === t.readable, t.writable === t.writable);
t.readable.getReader();
console.log("locked", t.readable.locked, t.writable.locked);

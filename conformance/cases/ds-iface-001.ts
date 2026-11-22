// The IDL face of DecompressionStream: typeof, the global property, the
// prototype's enumerable members, @@toStringTag, length and name, the
// brand check, a call without new, structuredClone, and the format
// conversion. "brotli" is in the CompressionFormat enumeration but not
// supported here, which the standard answers with a TypeError; "zstd"
// is not in the enumeration. bun accepts both, and the expected output
// is the specification's.
console.log(typeof DecompressionStream, DecompressionStream.name, DecompressionStream.length);
console.log(
  globalThis.DecompressionStream === DecompressionStream,
  "DecompressionStream" in globalThis,
  typeof globalThis.DecompressionStream,
);
console.log(Object.keys(DecompressionStream.prototype).join(","));
console.log(Object.prototype.toString.call(new DecompressionStream("gzip")));
for (const n of ["readable", "writable"]) {
  const d: any = Object.getOwnPropertyDescriptor(DecompressionStream.prototype, n);
  console.log(n, typeof d.get, d.set, d.enumerable, d.configurable);
  try {
    d.get.call({});
    console.log("brand ok");
  } catch (e: any) {
    console.log("brand", e.constructor.name);
  }
}
try {
  (DecompressionStream as any)("gzip");
  console.log("call ok");
} catch (e: any) {
  console.log("call", e.constructor.name);
}
try {
  structuredClone(new DecompressionStream("deflate"));
  console.log("clone ok");
} catch (e: any) {
  console.log("clone", e.name);
}
const t = new DecompressionStream("deflate-raw");
console.log("same", t.readable === t.readable, t.writable === t.writable);
const D: any = DecompressionStream;
const labels = ["deflate", "deflate-raw", "gzip", "brotli", "zstd", "GZIP", "", "undefined", "null"];
const values: any[] = ["deflate", "deflate-raw", "gzip", "brotli", "zstd", "GZIP", "", undefined, null];
for (let i = 0; i < values.length; i++) {
  try {
    new D(values[i]);
    console.log(labels[i], "ok");
  } catch (e: any) {
    console.log(labels[i], e.constructor.name);
  }
}
for (const [label, v] of [
  ["symbol", Symbol("gzip")],
  ["object", { toString: (): string => "deflate" }],
] as [string, any][]) {
  try {
    new D(v);
    console.log(label, "ok");
  } catch (e: any) {
    console.log(label, e.constructor.name);
  }
}
try {
  new D();
  console.log("missing ok");
} catch (e: any) {
  console.log("missing", e.constructor.name);
}

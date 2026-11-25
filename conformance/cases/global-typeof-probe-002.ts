// The usual feature test, then the class itself by its bare name.
if (typeof (globalThis as any).CompressionStream === "function") {
  const c = new CompressionStream("gzip");
  console.log(typeof c.readable, typeof c.writable);
} else {
  console.log("missing");
}
console.log(typeof (globalThis as any).crypto === "function" ? "fn" : "not fn");

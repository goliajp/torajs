// A string-literal key and a non-null assertion are the same probe.
console.log(
  typeof (globalThis as any)["Blob"],
  typeof (globalThis as any)["CompressionStream"],
  typeof (globalThis!).File,
);

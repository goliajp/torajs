// The in operator and the own property names of globalThis see the transform classes.
console.log("TransformStream" in globalThis, Object.getOwnPropertyNames(globalThis).includes("TransformStreamDefaultController"), typeof new CompressionStream("gzip").readable);

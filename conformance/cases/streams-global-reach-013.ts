// A satisfies expression over globalThis reads TransformStream off the global object.
console.log(typeof (globalThis satisfies any).TransformStream, typeof new CompressionStream("gzip").readable);

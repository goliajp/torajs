// An optional chain off globalThis reaches TransformStream beside a compression stream.
console.log(typeof (globalThis as any)?.TransformStream, typeof globalThis?.Math, typeof new CompressionStream("gzip").readable);

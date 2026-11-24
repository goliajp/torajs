// The two transform classes read off globalThis through a cast, beside a compression stream.
console.log(typeof (globalThis as any).TransformStream, typeof (globalThis as any).TransformStreamDefaultController, typeof new CompressionStream("gzip").readable);

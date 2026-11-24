// Destructuring globalThis reaches TransformStream beside a compression stream.
const { TransformStream: T } = globalThis as any;
console.log(typeof T, typeof new CompressionStream("gzip").readable);

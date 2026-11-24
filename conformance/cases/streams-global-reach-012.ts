// self is the global object and reaches TransformStream beside a compression stream.
const s: any = self;
console.log(s === globalThis, typeof s.TransformStream, typeof new CompressionStream("gzip").readable);

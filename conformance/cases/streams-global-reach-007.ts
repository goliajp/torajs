// globalThis stored in an object reaches TransformStream beside a compression stream.
const box: any = { g: globalThis };
console.log(typeof box.g.TransformStream, typeof new CompressionStream("gzip").readable);

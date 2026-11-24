// globalThis held in a variable reaches TransformStream beside a compression stream.
const g: any = globalThis;
console.log(typeof g.TransformStream, typeof new CompressionStream("gzip").readable);

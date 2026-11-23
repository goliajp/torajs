// DecompressionStream only in a type position, beside a reader of a
// compression stream's readable side.
let d: DecompressionStream | null = null;
const r: ReadableStreamDefaultReader = new CompressionStream("gzip").readable.getReader();
console.log(d === null, typeof r.read);

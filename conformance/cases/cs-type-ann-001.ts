// TransformStream and its controller in a type position beside a
// compression stream, which never hands either to the program.
let t: TransformStream | null = null;
let k: TransformStreamDefaultController | null = null;
const c = new CompressionStream("gzip");
console.log(t === null, k === null, typeof c.readable);

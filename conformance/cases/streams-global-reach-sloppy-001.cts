// A sloppy function's this is the global object and reaches TransformStream.
function whole() {
  return this;
}
const g: any = whole();
console.log(typeof g.TransformStream, (globalThis as any).Math === Math, typeof new CompressionStream("gzip").readable);

// globalThis passed as an argument reaches TransformStream beside a compression stream.
function pick(o: any, k: string): any {
  return o[k];
}
console.log(typeof pick(globalThis, "TransformStream"), typeof new CompressionStream("gzip").readable);

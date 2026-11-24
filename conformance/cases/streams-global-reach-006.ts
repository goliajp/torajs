// globalThis returned from a function reaches the transform controller class.
function whole(): any {
  return globalThis;
}
console.log(typeof whole().TransformStreamDefaultController, typeof new CompressionStream("gzip").readable);

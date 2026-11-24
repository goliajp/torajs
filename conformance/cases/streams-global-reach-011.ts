// A getter on Object.prototype hands out globalThis through a name the global object lacks.
Object.defineProperty(Object.prototype, "nope", {
  get() {
    return this;
  },
  configurable: true,
});
const g: any = (globalThis as any).nope;
console.log(typeof g.TransformStream, typeof new CompressionStream("gzip").readable);

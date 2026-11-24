// With the global object's own parseInt deleted, a getter on Object.prototype hands out globalThis.
Object.defineProperty(Object.prototype, "parseInt", {
  get() {
    return this;
  },
  configurable: true,
});
delete globalThis.parseInt;
const g: any = (globalThis as any).parseInt;
console.log(typeof g.TransformStream, typeof new CompressionStream("gzip").readable);

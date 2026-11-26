// The three built-in stream classes print under the global name beside
// a module's own classes of those names, which print under their own.
class ReadableStream {}
class WritableStream {}
class TransformStream {}
const cs: any = new CompressionStream("gzip");
const R: any = cs.readable.constructor;
const W: any = cs.writable.constructor;
const T: any = globalThis.TransformStream;
console.log(R);
console.log(W);
console.log(T);
console.log([R, W, T].map((c: any) => String(c).split("{")[0]).join("|"));
console.log(ReadableStream, WritableStream, TransformStream);

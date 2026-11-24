// A module's own function, let, exported function or captured const of
// a stream name leaves the built-in class on the global object.
function ReadableStream() {
  return 1;
}
let WritableStream: any = 5;
export function TransformStream() {
  return 2;
}
const CountQueuingStrategy = 5;
const seen = () => CountQueuingStrategy;
const R: any = globalThis.ReadableStream;
const W: any = globalThis.WritableStream;
const T: any = globalThis.TransformStream;
const C: any = globalThis.CountQueuingStrategy;
console.log(typeof R, R === (ReadableStream as any), typeof R.prototype.getReader);
console.log(typeof W, WritableStream, typeof W.prototype.getWriter);
console.log(typeof T, T === (TransformStream as any), typeof T.prototype.constructor);
console.log(typeof C, seen(), typeof C.prototype.constructor);

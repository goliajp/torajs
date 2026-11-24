// The bare name, in a value and in a type position, stays the module's
// own class beside a read of the global object's property.
class ReadableStream {
  mine = 1;
}
const r: ReadableStream = new ReadableStream();
console.log(r.mine, typeof (globalThis as any).ReadableStream);

// A direct read of the global object's property beside a module's own
// class of the name reads the built-in class.
class ReadableStream {
  mine = 1;
}
const G: any = globalThis.ReadableStream;
console.log(typeof G, G === (ReadableStream as any));

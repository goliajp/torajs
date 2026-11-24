// A const bound to a named class expression of a stream name keeps its
// class and its name; the global object keeps the built-in class.
const ReadableStream = class ReadableStream {
  mine = 1;
};
const G: any = (globalThis as any).ReadableStream;
console.log(typeof G, G === (ReadableStream as any), typeof G.prototype.getReader, ReadableStream.name);

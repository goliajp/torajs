// A built-in stream made by another built-in class is an instance of
// the global object's class, named by the global name, beside a
// module's own class of that name.
class ReadableStream {
  mine = 1;
}
const G: any = (globalThis as any).ReadableStream;
const r: any = new CompressionStream("gzip").readable;
console.log(
  typeof G,
  G === (ReadableStream as any),
  r instanceof ReadableStream,
  r instanceof G,
  r.constructor === G,
  G.name,
  r.constructor.name,
  Object.getPrototypeOf(r).constructor.name,
);

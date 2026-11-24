// A script's own class of a stream name is a lexical binding, no
// property of the global object, which still holds the built-in class.
class ReadableStream {
  mine = 1;
}
console.log(
  typeof (globalThis as any).ReadableStream,
  new ReadableStream() instanceof ReadableStream,
  typeof new CompressionStream("gzip").readable,
);

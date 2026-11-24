// A write to the global object's property replaces the built-in class
// there and leaves the module's own class alone.
class ReadableStream {
  mine = 1;
}
(globalThis as any).ReadableStream = 7;
console.log((globalThis as any).ReadableStream, typeof ReadableStream);

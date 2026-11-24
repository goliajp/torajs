// A class of a stream name declared inside a function leaves the
// built-in class on the global object.
function f(): number {
  class ReadableStream {
    mine = 1;
  }
  return new ReadableStream().mine;
}
console.log(typeof (globalThis as any).ReadableStream, f());

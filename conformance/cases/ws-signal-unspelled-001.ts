// A writable stream's controller has a `signal` (Streams, the
// WritableStreamDefaultController interface) even when the program never
// names the class of that signal; it fires when the stream is aborted.

new WritableStream({
  start(c: any) {
    console.log(typeof c.signal, c.signal instanceof Object, c.signal.aborted);
    console.log("signal" in c, typeof c?.signal);
  },
});

new WritableStream({
  start({ signal }: any) {
    console.log(typeof signal);
  },
});

const w = new WritableStream({
  start(c: any) {
    c.signal.addEventListener("abort", () =>
      console.log("abort", c.signal.aborted, c.signal.reason),
    );
  },
});
w.abort("r").then(() => console.log("done"));

// microtask interleaving of the five transform stream algorithms
// (pull, write, close, abort, cancel) against a counter chain
let n = 0;
let limit = 0;
function step(): void {
  n++;
  if (n < limit) {
    Promise.resolve().then(step);
  }
}
function counter(): void {
  n = 0;
  limit = 12;
  Promise.resolve().then(step);
}
function log(s: string): void {
  console.log(s + " @" + n);
}
function idle(): Promise<any> {
  return new Promise((r: any) => setTimeout(r, 0));
}
async function main(): Promise<void> {
  // write: a read is pending, so backpressure is false when the write runs
  {
    const ts = new TransformStream();
    const w = ts.writable.getWriter();
    const r = ts.readable.getReader();
    await idle();
    r.read().then((v: any) => log("W.read " + v.value));
    await idle();
    counter();
    w.write("a").then(() => log("W.write"));
    await idle();
  }
  // close: the default flush closes the readable side
  {
    const ts = new TransformStream();
    const w = ts.writable.getWriter();
    const r = ts.readable.getReader();
    await idle();
    r.closed.then(() => log("C.rclosed"));
    counter();
    w.close().then(() => log("C.close"));
    await idle();
  }
  // cancel: readable.cancel goes through the source cancel algorithm
  {
    const ts = new TransformStream();
    const w = ts.writable.getWriter();
    const r = ts.readable.getReader();
    await idle();
    w.closed.catch((e: any) => log("X.wclosed " + e));
    counter();
    r.cancel("x").then(() => log("X.cancel"));
    await idle();
  }
  // abort: writable.abort goes through the sink abort algorithm
  {
    const ts = new TransformStream();
    const w = ts.writable.getWriter();
    const r = ts.readable.getReader();
    await idle();
    r.closed.catch((e: any) => log("A.rclosed " + e));
    counter();
    w.abort("y").then(() => log("A.abort"));
    await idle();
  }
  // pull: the second pull starts when the first pull's promise settles
  {
    const ts = new TransformStream();
    const w = ts.writable.getWriter();
    const r = ts.readable.getReader();
    await idle();
    counter();
    w.write("a").then(() => log("P.write a"));
    w.write("b").then(() => log("P.write b"));
    w.write("c").then(() => log("P.write c"));
    w.write("d").then(() => log("P.write d"));
    r.read().then((v: any) => log("P.read " + v.value));
    r.read().then((v: any) => log("P.read " + v.value));
    r.read().then((v: any) => {
      log("P.read " + v.value);
      // issued after the enqueue of "c" set backpressure and before the
      // first pull's promise settles, so the second pull runs from pullAgain
      r.read().then((u: any) => log("P.read " + u.value));
    });
    await idle();
  }
}
main();

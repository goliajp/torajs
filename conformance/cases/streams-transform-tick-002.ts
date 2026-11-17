// microtask timing of the pull algorithm: chunks enqueued outside
// transform settle the first pull while a third read waits on pullAgain,
// and the write blocked on backpressure runs when the second pull starts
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
  let ctl: any = undefined;
  const ts = new TransformStream({
    start(c: any) {
      ctl = c;
    },
    transform(x: any, c: any) {
      log("transform " + x);
      c.enqueue(x);
    },
  });
  const w = ts.writable.getWriter();
  const r = ts.readable.getReader();
  await idle();
  counter();
  r.read().then((v: any) => log("read " + v.value));
  r.read().then((v: any) => log("read " + v.value));
  ctl.enqueue("a");
  ctl.enqueue("b");
  r.read().then((v: any) => log("read " + v.value));
  w.write("x").then(() => log("write x"));
  await idle();
}
main();

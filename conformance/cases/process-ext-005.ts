// an `error` emitted with no listener, and a `once` listener's removal.
// The expected output is Node's. bun 1.4.4 differs on both: an `error`
// that is not an Error is reported as uncaught instead of thrown (and
// the run exits 1), and a `once` listener leaves without a
// `removeListener` event.
for (const v of [{ a: 1 }, "boom", "it's", 42, undefined, null, [1, "x"], { s: "q", n: { m: [1, 2] } }]) {
  try {
    process.emit("error", v as any);
  } catch (e: any) {
    console.log(e.name, e.code, e instanceof TypeError, e instanceof Error, e.context === v);
    console.log(String(e));
  }
}
const err = new Error("as is");
try {
  process.emit("error", err);
} catch (e: any) {
  console.log(e === err, e.code);
}

const order: string[] = [];
const f = (n: number) => order.push("run " + n);
const removed = (ev: string, l: any) => order.push("removed " + ev + " " + (l === f));
process.on("removeListener", removed);
process.once("tick", f);
process.emit("tick", 1);
process.emit("tick", 2);
console.log(order.join(", "));
console.log(process.listenerCount("tick"));

// the `once` entry leaves, not the plain one added before it
order.length = 0;
process.on("tock", f);
process.once("tock", f);
process.emit("tock", 3);
process.emit("tock", 4);
console.log(order.join(", "));
console.log(process.listenerCount("tock"));

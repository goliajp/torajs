// ticks against async functions' continuations: the ticks queued by
// the script run before any continuation; one queued inside a
// continuation waits for every continuation the chain still queues
async function f(): Promise<void> {
  console.log("f0");
  await null;
  console.log("f1");
  process.nextTick(() => console.log("tick in f"));
  await null;
  console.log("f2");
  await null;
  console.log("f3");
}
async function g(): Promise<void> {
  await null;
  console.log("g1");
  process.nextTick(() => console.log("tick in g"));
  queueMicrotask(() => console.log("q in g"));
  await null;
  console.log("g2");
}
f();
g().then(() => console.log("g done"));
process.nextTick(() => console.log("tick main"));
Promise.resolve().then(() => console.log("p main"));
console.log("sync end");

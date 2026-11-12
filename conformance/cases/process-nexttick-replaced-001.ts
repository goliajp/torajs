// process.nextTick replaced by a compound write: every call after it
// runs the replacement, which queues nothing on the tick queue
let calls = 0;
(process as any).nextTick &&= (callback: (...args: any[]) => void, ...args: any[]): void => {
  calls++;
  console.log("replacement", calls, args.length);
  callback(...args);
};
process.nextTick(() => console.log("callback one"));
process.nextTick((n: number) => console.log("callback two", n), 2);
console.log("sync", calls);
queueMicrotask(() => console.log("microtask", calls));

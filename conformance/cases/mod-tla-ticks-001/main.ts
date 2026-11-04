// s queues a chain of three reactions in the synchronous pass, t
// awaits once; t's evaluation settles in the first tick, and p and
// main run in the reaction to it (ExecuteAsyncModule's onFulfilled,
// §16.2.1.5.3.2), one tick later, between s's second and third
import "./s.ts";
import "./p.ts";
console.log("main body");

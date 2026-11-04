// p has no top-level await but depends on t, which has: p waits for
// t (§16.2.1.5.3.1 [[PendingAsyncDependencies]]) while s, which
// depends on nothing asynchronous, runs in the synchronous pass; p and
// then main run once t has settled (§16.2.1.5.3.4)
import { pv, tv } from "./p.ts";
import "./s.ts";
console.log("main body", pv, tv());

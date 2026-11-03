// two modules with top-level await, x and y, and a parent q of both;
// when x settles, a, b and d are gathered (a first, d through a) and
// run in [[AsyncEvaluationOrder]], post-order a, b, d (§16.2.1.5.3.4
// AsyncModuleExecutionFulfilled steps 7-8); q and main wait for y
import "./a.ts";
import "./b.ts";
import "./d.ts";
import { qv } from "./q.ts";
console.log("main body", qv);

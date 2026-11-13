// the entry's own top-level `performance` is a binding of the entry
// alone (§16.2.1.6): a library's free `performance` is the global one
import { kind, nowOk, tag } from "./lib.ts";
const performance = { now: (): number => -1 };
console.log(performance.now(), kind(), nowOk(), tag());

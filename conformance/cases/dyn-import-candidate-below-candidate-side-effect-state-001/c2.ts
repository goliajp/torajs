import { cfg } from "./cfg.ts";
export function f() { return 1; }
if (cfg.done) console.log("c2 saw done");

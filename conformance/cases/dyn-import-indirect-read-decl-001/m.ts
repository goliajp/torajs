import { cfg } from "./cfg.ts";
const k = cfg.x.v;
if (k !== 1) console.log("bad k", k);
export function f() { return 1; }

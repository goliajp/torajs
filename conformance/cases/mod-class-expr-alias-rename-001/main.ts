import { K as L, h, plain } from "./a.ts";
const made = h.make();
console.log(new L().v, h.same(), made instanceof h, made instanceof L, new plain().m());

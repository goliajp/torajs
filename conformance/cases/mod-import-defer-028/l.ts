import defer * as ns from "./x.ts";

console.log("l body");
console.log(ns.c, ns.w, Object.keys(ns).join(","));

export const l = 1;

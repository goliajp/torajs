import { ready } from "./b.ts";
console.log("a body", ready());
export const v = 8;
export function pick(a: number = v) { return a; }

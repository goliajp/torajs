// the same in the entry module, which also imports the library's class
// K under another name, so the library's K is the one renamed
import { K as L, mk, report } from "./t.ts";
class K {
  w: number = 2;
}
const seen: string[] = [];
let calls = 0;
function mix(c: any): any {
  return c;
}
function f(): void {
  calls = calls + 1;
}
class Base {}
const thunks: (() => any)[] = [];
function later(t: () => any): any {
  thunks.push(t);
  return Base;
}
try {
  const h = class K extends mix(K) {};
  seen.push("mix " + typeof h);
} catch (e) {
  seen.push("mix " + (e instanceof ReferenceError));
}
try {
  const h = class K extends (f(), K) {};
  seen.push("comma " + typeof h);
} catch (e) {
  seen.push("comma " + (e instanceof ReferenceError) + " " + calls);
}
try {
  const h = class K extends mix((() => K)()) {};
  seen.push("call " + typeof h);
} catch (e) {
  seen.push("call " + (e instanceof ReferenceError));
}
const g = class K extends later(() => K) {};
seen.push("later " + (thunks[0]() === g));
try {
  seen.push("mk " + typeof mk());
} catch (e) {
  seen.push("mk " + (e instanceof ReferenceError));
}
console.log(report());
console.log(seen.join(", ") + ", " + new L().v + " " + new K().w);

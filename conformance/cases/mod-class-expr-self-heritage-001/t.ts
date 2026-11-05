// a named class expression binds its own name, uninitialized, before
// its heritage is evaluated (§15.7.14 steps 3-8): a read of that name
// in the heritage, directly or from a function the heritage calls,
// raises a ReferenceError (§8.1.1.1 step 4) instead of reading the
// module's class of the same spelling, and a read deferred until after
// the definition answers the class expression itself
export class K {
  v: number = 1;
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
export const mk = () => class K extends mix(K) {};
export function report(): string {
  return seen.join(", ");
}

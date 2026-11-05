// a class binds its own name before its heritage is evaluated and
// initializes it only after (§15.7.14 steps 3-8), so a heritage that
// reads the name inside a larger expression raises a ReferenceError
// where the read is evaluated (§8.1.1.1 step 4): after the calls ahead
// of it, in a declaration, in an expression, and under `new`
function mix(c: any): any {
  return c;
}
let calls = 0;
function f(): void {
  calls = calls + 1;
}
const seen: string[] = [];
try {
  class K extends mix(K) {}
  seen.push("decl " + typeof K);
} catch (e) {
  seen.push("decl " + (e instanceof ReferenceError));
}
try {
  class K extends (f(), K) {}
  seen.push("comma " + typeof K);
} catch (e) {
  seen.push("comma " + (e instanceof ReferenceError) + " " + calls);
}
try {
  class K extends mix((() => K)()) {}
  seen.push("call " + typeof K);
} catch (e) {
  seen.push("call " + (e instanceof ReferenceError));
}
try {
  const h = class K extends mix(typeof K) {};
  seen.push("typeof " + typeof h);
} catch (e) {
  seen.push("typeof " + (e instanceof ReferenceError));
}
try {
  const o = new (class K extends mix(K) {})();
  seen.push("new " + typeof o);
} catch (e) {
  seen.push("new " + (e instanceof ReferenceError));
}
class Base {
  n: number = 7;
}
const thunks: (() => any)[] = [];
function later(t: () => any): any {
  thunks.push(t);
  return Base;
}
class L extends later(() => L) {}
seen.push("later " + (thunks[0]() === L) + " " + new L().n);
console.log(seen.join(", "));

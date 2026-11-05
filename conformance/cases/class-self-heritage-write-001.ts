// a write of a class's own name in its heritage evaluates the value
// and then raises a ReferenceError: the name is bound and still
// uninitialized there (§15.7.14 steps 3-8, §9.1.1.1.5 step 3); an
// update reads the name first and raises before any store
class Base {}
let calls = 0;
function one(): number {
  calls = calls + 1;
  return 1;
}
function mix(c: any): any {
  return c;
}
class K {}
const seen: string[] = [];
try {
  const g = class K extends mix((K = one(), Base)) {};
  seen.push("expr " + typeof g);
} catch (e) {
  seen.push("expr " + (e instanceof ReferenceError) + " " + calls);
}
try {
  class L extends mix((L = one(), Base)) {}
  seen.push("decl " + typeof L);
} catch (e) {
  seen.push("decl " + (e instanceof ReferenceError) + " " + calls);
}
try {
  const g = class K extends mix((K++, Base)) {};
  seen.push("update " + typeof g);
} catch (e) {
  seen.push("update " + (e instanceof ReferenceError));
}
seen.push("outer " + typeof K);
console.log(seen.join(", "));

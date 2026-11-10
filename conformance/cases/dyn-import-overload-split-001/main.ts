// a module only import() reaches whose exported function has overload
// signatures still initializes when that import is evaluated, after the
// code that requested it
const p = import("./m.ts");
console.log("after-call");
p.then((m: any) => console.log(m.v, m.twice(2), m.twice("ab")));

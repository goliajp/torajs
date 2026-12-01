// An `any` argument for a `string[]` parameter of a function value a call
// returns: an array-like object reads by index.
type Op = (a: string[]) => string;
const one: number = JSON.parse("1");
const impl: Op = (a: string[]) => a[0] + "!";
function op(a: string[]) { return a.join("-"); }
function pick(fs: Op[]): Op { return fs[0]; }
function user(fs: Op[], v: any) { return pick(fs)(v); }
console.log(user([impl], ["x" + one]));
console.log(user([impl], { 0: "y", length: 1 }));
console.log(op(["p", "q"]));

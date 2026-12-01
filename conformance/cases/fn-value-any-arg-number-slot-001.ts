// An `any` argument for a `number` parameter of a function value binds as
// passed: a string concatenates and an object converts to its string.
type Op = (n: number) => unknown;
const one: number = JSON.parse("1");
const impl: Op = (n: number) => n + 1;
function op(n: number) { return n * 100; }
function user(op: Op, v: any) { return op(v); }
console.log(String(user(impl, one)));
console.log(String(user(impl, "5")));
console.log(String(user(impl, {})));
console.log(String(op(2)));

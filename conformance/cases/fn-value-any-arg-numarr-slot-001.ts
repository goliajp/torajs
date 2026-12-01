// A `number[]` built from `any` elements reaches a `number[]` parameter of
// a function value as an array of boxed values: every element reads as the
// number it holds.
type Op = (a: number[]) => number;
const one: number = JSON.parse("1");
const impl: Op = (a: number[]) => a[0] + a.length;
function op(a: number[]) { return a.length * 100; }
function user(fs: Op[], v: any) { const op = fs[0]; return op(v); }
function userJ(fs: Op[], src: string) { const op = fs[0]; return op(JSON.parse(src)); }
console.log(user([impl], [one, 2]));
console.log(userJ([impl], '[1,2]'));
console.log(op([1, 2]));

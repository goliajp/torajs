// An `any` argument for a `string` parameter of a function value binds as
// passed: an object with a `length` is read, not converted to a string.
type Op = (s: string) => unknown;
const one: number = JSON.parse("1");
const impl: Op = (s: string) => s.length;
function opTop(s: string) { return s + "?"; }
function user(fs: Op[], v: any) { const op = fs[0]; return op(v); }
console.log(String(user([impl], "ab" + one)));
console.log(String(user([impl], { length: 41 })));
console.log(String(opTop("z")));

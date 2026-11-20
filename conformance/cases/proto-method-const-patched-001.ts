// a program that replaces Object.prototype.isPrototypeOf before storing
// it: the stored value is the replacement, and `&&` yields what it
// returns, not a boolean (§13.13)
(Object.prototype as any).isPrototypeOf = function (): any { return 7; };
const isP = Object.prototype.isPrototypeOf;
const a: any = {};
const yes: boolean = a !== null;
const f = (): any => yes && isP.call(a, a);
console.log(isP.call(a, a), f());
function g(): any { return yes && isP.call(a, a); }
console.log(g());

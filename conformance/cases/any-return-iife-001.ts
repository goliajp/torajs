// An immediately called closure whose written return type the value it
// hands back does not match returns that value as it is.
type S = { s: string };
const o: any = JSON.parse('{"q":0}');
const A: any = JSON.parse("[9,8]");

console.log(typeof ((): string => o.s)());
console.log(typeof ((): number => o.s)());
console.log(typeof ((): boolean => o.s)());
const v = ((): string => o.s)();
console.log(typeof v, v === undefined, String(v));
const arr = ((): string => A)();
console.log(typeof arr, Array.isArray(arr));
console.log(typeof ((): string => o.q)(), ((): number => o.q)() + 1);
const obj = ((): S => o.s)();
console.log(typeof obj);
console.log(typeof (function (): string { return o.s })());
console.log(typeof ((x: any): string => x.s)(o));
function w() { return typeof ((): string => o.s)() }
console.log(w());
console.log(typeof ((): string | undefined => o.s)());

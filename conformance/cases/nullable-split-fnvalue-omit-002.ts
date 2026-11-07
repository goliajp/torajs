// omitted optional parameters of literal, union and pointer types through a function value
function m(x?: "a" | "b" | null): string { return x === undefined ? "u" : x === null ? "n" : x }
const fm: (x?: "a" | "b" | null) => string = m;
console.log(fm(), fm(null), fm("a"));
function l(x?: "a"): string { return x === undefined ? "u" : x }
const fl: (x?: "a") => string = l;
console.log(fl(), fl("a"));
function n1(x?: 1 | 2): string { return x === undefined ? "u" : String(x) }
const fn1: (x?: 1 | 2) => string = n1;
console.log(fn1(), fn1(2));
function t(x?: true): string { return x === undefined ? "u" : String(x) }
const ft: (x?: true) => string = t;
console.log(ft(), ft(true));
function b(x?: bigint | null): string { return x === undefined ? "u" : x === null ? "n" : String(x) }
const fb: (x?: bigint | null) => string = b;
console.log(fb(), fb(null), fb(3n));
function b2(x?: bigint): string { return x === undefined ? "u" : String(x) }
const fb2: (x?: bigint) => string = b2;
console.log(fb2(), fb2(4n));
function u(x?: string | number): string { return x === undefined ? "u" : String(x) }
const fu: (x?: string | number) => string = u;
console.log(fu(), fu(1), fu("s"));
function sy(x?: symbol): string { return x === undefined ? "u" : "s" }
const fsy: (x?: symbol) => string = sy;
console.log(fsy(), fsy(Symbol()));
function d(x?: Date): string { return x === undefined ? "u" : "d" }
const fd: (x?: Date) => string = d;
console.log(fd(), fd(new Date(0)));
function two(x: number, y?: "p" | "q"): string { return x + (y === undefined ? "u" : y) }
const ftwo: (x: number, y?: "p" | "q") => string = two;
console.log(ftwo(1), ftwo(2, "q"));
console.log(m(), l(), n1(), t(), b(), b2(), u(), sy(), d(), two(3));

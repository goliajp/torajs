// An `undefined` argument passed through a function value reaches a
// pointer-shaped `T | null` parameter as `undefined`, not as `null`:
// a defaulted one binds its default, an optional one sees `undefined`.
class C { n = 1 }
function h(x: (() => number) | null = () => 3): number { return x === null ? -1 : x() }
const f1: (x: (() => number) | null | undefined) => number = h;
console.log(f1(undefined));
const f2: (x?: (() => number) | null) => number = h;
console.log(f2(undefined));
console.log(f2());
function k(x?: (() => number) | null): number { return x === null ? -1 : x === undefined ? -2 : x() }
const f3: (x?: (() => number) | null) => number = k;
console.log(f3(undefined));
console.log(k(undefined));
function hn(x: number | null = 3): number { return x === null ? -1 : x }
const f4: (x?: number | null) => number = hn;
console.log(f4(undefined));
console.log(h(undefined), h(null), k(null), hn(undefined), hn(null));

function a(x?: number[] | null): string { return x === null ? "null" : x === undefined ? "undef" : "arr" + x.length }
function b(x?: string | null): string { return x === null ? "null" : x === undefined ? "undef" : "s:" + x }
function c(x?: C | null): string { return x === null ? "null" : x === undefined ? "undef" : "C" + x.n }
function d(x?: { k: number } | null): string { return x === null ? "null" : x === undefined ? "undef" : "o" + x.k }
function e(x?: boolean | null): string { return x === null ? "null" : x === undefined ? "undef" : "b" + x }
function g(x?: number | null): string { return x === null ? "null" : x === undefined ? "undef" : "n" + x }
function m(x?: Map<string, number> | null): string { return x === null ? "null" : x === undefined ? "undef" : "m" + x.size }
const fa: (x?: number[] | null) => string = a;
const fb: (x?: string | null) => string = b;
const fc: (x?: C | null) => string = c;
const fd: (x?: { k: number } | null) => string = d;
const fe: (x?: boolean | null) => string = e;
const fg: (x?: number | null) => string = g;
const fm: (x?: Map<string, number> | null) => string = m;
console.log(fa(undefined), fa(null), fa(), fa([1]));
console.log(fb(undefined), fb(null), fb(), fb("z"));
console.log(fc(undefined), fc(null), fc(), fc(new C()));
console.log(fd(undefined), fd(null), fd(), fd({ k: 2 }));
console.log(fe(undefined), fe(null), fe(), fe(false));
console.log(fg(undefined), fg(null), fg(), fg(5));
console.log(fm(undefined), fm(null), fm(new Map()));

function h2(x: number[] | null = [7]): string { return x === null ? "null" : "arr" + x.length }
function h3(x: string | null = "dflt"): string { return x === null ? "null" : x }
function h4(x: C | null = new C()): string { return x === null ? "null" : "C" + x.n }
const g2: (x?: number[] | null) => string = h2;
const g3: (x?: string | null) => string = h3;
const g4: (x?: C | null) => string = h4;
console.log(g2(undefined), g2(null), g2(), g2([1, 2]));
console.log(g3(undefined), g3(null), g3(), g3("q"));
console.log(g4(undefined), g4(null), g4());
let u: number[] | null | undefined = undefined;
console.log(fa(u), g2(u));

const ar = (x: (() => number) | null = () => 4): number => x === null ? -1 : x();
function call1(f: (x?: (() => number) | null) => number): number { return f(undefined) }
function call2(f: (x?: number[] | null) => string): string { return f(undefined) + "/" + f(null) }
console.log(call1(k), call1(h), call1(ar));
console.log(call2(a));
const o = { m(x?: C | null): string { return x === null ? "null" : x === undefined ? "undef" : "C" + x.n } };
const om: (x?: C | null) => string = o.m;
console.log(om(undefined), om(null), om(new C()));
const fs: Array<(x?: (() => number) | null) => number> = [k, h];
for (const f of fs) console.log(f(undefined), f(null));

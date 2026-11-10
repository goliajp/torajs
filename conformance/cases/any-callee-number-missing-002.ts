function a(x: number): string { return String(x); }
function b(x: number): string { return `${x}`; }
function c(x: number): number { return x ?? 5; }
function d(x: number): string { return JSON.stringify([x, {v: x}]); }
function e(x: number): number[] { return [x]; }
function h(x: number): boolean { return x == null; }
function k(x: number): string { return "" + x; }
function m(x: number): number { const y = x; return y; }
function n(x: number): boolean { return Number.isNaN(x); }
function q(x: number): string { return x.toString(); }
const all: any[] = [a, b, c, d, e, h, k, m, n];
for (const g of all) console.log(g());
{ const g: any = q; try { console.log(g()); } catch (err) { console.log(err instanceof TypeError); } }
console.log(a(1), b(1), c(1), d(1), e(1), h(1), k(1), m(1), n(1), q(1));

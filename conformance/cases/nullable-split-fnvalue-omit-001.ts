// an optional parameter reached through a function value with the argument left out
function m(x?: Map<string, number> | null): string { return x === null ? "null" : x === undefined ? "undef" : "m" + x.size }
const fm: (x?: Map<string, number> | null) => string = m;
console.log(fm(), fm(undefined), fm(null), fm(new Map([["a", 1]])));
function n(x?: Map<string, number>): string { return x === undefined ? "undef" : "m" + x.size }
const fn: (x?: Map<string, number>) => string = n;
console.log(fn(), fn(undefined), fn(new Map()));
function q(a: number, x?: number[] | null, y?: string): string { return a + ":" + (x === undefined ? "u" : x === null ? "n" : x.length) + ":" + (y ?? "-") }
const fq: (a: number, x?: number[] | null, y?: string) => string = q;
console.log(fq(1), fq(2, null), fq(3, [1, 2]), fq(4, undefined, "s"));
function s(x?: Set<number> | null, r?: RegExp, d?: Date | null): string {
  return (x === undefined ? "u" : x === null ? "n" : "s" + x.size) + (r === undefined ? "u" : "r") + (d === undefined ? "u" : d === null ? "n" : "d")
}
const fs: (x?: Set<number> | null, r?: RegExp, d?: Date | null) => string = s;
console.log(fs(), fs(null), fs(new Set([1]), /a/), fs(undefined, undefined, null));

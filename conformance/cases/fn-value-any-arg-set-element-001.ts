// An `any` argument for a Set parameter of a function value called out of
// an array element.
type Op = (s: Set<number>) => number;
const one: number = JSON.parse("1");
const impl: Op = (s: Set<number>) => (s.has(1) ? 10 : 0) + s.size;
function opTop(s: Set<number>) { return s.size * 100; }
function user(fs: Op[], v: any) { return fs[0](v); }
console.log(user([impl], new Set<number>([one])));
console.log(user([impl], { has: (k: number) => true, size: 5 }));
console.log(opTop(new Set<number>([1])));

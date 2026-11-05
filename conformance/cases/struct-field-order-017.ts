// A literal spreading a value that may hold a reordered class instance
// and defining an accessor besides: the instance's keys come first, in
// its own order, and the accessor is a property of the copy at its
// place in the literal, run when it is read.

class N { x = 1; y = 2; z = 3 }
class P { y = 7; x = 8; z = 3 }
const n: N = new P();
const o: { x: number; y: number } = n;

let calls = 0;
const g = { ...o, get gg(): number { calls++; return 100; } };
console.log(calls, JSON.stringify(g), g.y, calls, g.gg, calls);

const h = { a: 0, ...o, set s(v: number) { calls = v; } };
h.s = 40;
console.log(calls, JSON.stringify(h), h.y, Object.keys(h).join());

const both = { get v(): number { return calls * 2; }, ...o, set v(x: number) { calls = x; } };
both.v = 5;
console.log(both.v, JSON.stringify(both));

const k = "w";
const e = { ...o, [k]: 1 };
console.log(JSON.stringify(e), e.w, e.x);
const f = { ...o, __proto__: null };
console.log(JSON.stringify(f), f.x);
